use crate::application::TodoApp;
use crate::buffer::Buffer;
use crate::task::Task;
use crate::utils::{Rect, border};
use crate::widgets::{ContainerWidget, Widget};
use chrono::Local;
use crossterm::style::Stylize;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, process::Command};

// A project contains a list of tasks
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub tasks: Vec<Task>,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectContainer {
    projects: Vec<Project>,
    selected: usize,
    focused: bool,
}

impl Project {
    pub fn add_task(&mut self, task_title: String) {
        self.tasks.push(Task {
            title: task_title,
            content: String::new(),
            created_at: Local::now(),
            modified_at: Local::now(),
            done: false,
        });
    }

    pub fn remove_selected_task(&mut self, task_index: usize) {
        if !self.tasks.is_empty() {
            self.tasks.remove(task_index);
        }
    }

    pub fn edit_task(&mut self, task_index: usize) -> Result<bool, String> {
        // make sure we only edit a task that actually exists
        let Some(task) = self.tasks.get_mut(task_index) else {
            return Ok(false);
        };
        // prepare temporary file for task content edits
        let directory = TodoApp::data_directory_path();
        fs::create_dir_all(&directory)
            .map_err(|error| format!("Could not create data directory: {error}"))?;
        let path = directory.join("task.edit");
        let mut file = fs::File::create_new(&path)
            .map_err(|error| format!("Could not create task.edit: {error}"))?;
        // edit file
        let edited = (|| {
            file.write_all(task.content.as_bytes())
                .map_err(|error| format!("Could not write task.edit: {error}"))?;
            drop(file);
            let status = Command::new("vim")
                .arg(&path)
                .status()
                .map_err(|error| format!("Could not start Vim: {error}"))?;
            if !status.success() {
                return Err(format!("Vim failed: {status}"));
            }

            fs::read_to_string(&path).map_err(|error| format!("Could not read task.edit: {error}"))
        })();
        // cleanup file
        let file_cleanup = fs::remove_file(&path);
        let new_content = edited?;
        file_cleanup.map_err(|error| format!("Could not remove task.edit: {error}"))?;

        if new_content == task.content {
            return Ok(false);
        }
        task.content = new_content;
        Ok(true)
    }

    pub fn toggle_task_done(&mut self, task_index: usize) {
        let task = self.tasks.get_mut(task_index).unwrap();
        task.done = !task.done;
    }
}

impl ProjectContainer {
    pub fn new(focused: bool) -> Self {
        ProjectContainer {
            projects: Vec::new(),
            selected: 0,
            focused,
        }
    }

    pub fn add_project(&mut self, project_name: String) {
        if !project_name.is_empty() {
            self.projects.push(Project {
                title: project_name,
                tasks: Vec::new(),
                done: false,
            });
            self.selected = self.projects.len() - 1;
        }
    }

    pub fn remove_selected_project(&mut self) {
        if !self.projects.is_empty() {
            let selected_ = self.selected;

            if self.selected <= 1 {
                self.selected = 0
            } else {
                self.selected -= 1;
            }
            self.projects.remove(selected_);
        }
    }

    pub fn current_project(&mut self) -> Option<&mut Project> {
        self.projects.get_mut(self.selected)
    }
}

impl ContainerWidget for ProjectContainer {
    fn move_up(&mut self) {
        if !self.projects.is_empty() {
            if self.selected != 0 {
                self.selected -= 1;
            } else {
                self.selected = self.projects.len() - 1;
            }
        }
    }

    fn move_down(&mut self) {
        if !self.projects.is_empty() {
            if self.selected != (self.projects.len() - 1) {
                self.selected += 1;
            } else {
                self.selected = 0;
            }
        }
    }

    fn is_focused(&self) -> bool {
        self.focused
    }

    fn set_focus(&mut self, focus: bool) {
        self.focused = focus;
    }
}

impl Widget for ProjectContainer {
    fn rect(&self, available_area: &Rect) -> Rect {
        available_area.clone()
    }

    fn render(&self, buffer: &mut Buffer, available_area: &Rect) {
        let mut area = self.rect(available_area);
        border(
            buffer,
            &mut area,
            self.is_focused(),
            String::from("Projects"),
            None,
            None,
        );
        let title_width = usize::from(area.width.saturating_sub(3));
        for (i, project) in self
            .projects
            .iter()
            .take(usize::from(area.height))
            .enumerate()
        {
            let mut styled_project = format!("{i}: {:title_width$}", project.title).white();

            if i == self.selected {
                styled_project = styled_project.black().on_white();
            }
            buffer.write_string(&area, area.x, area.y + i as u16, styled_project);
        }
    }
}
