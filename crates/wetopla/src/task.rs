use std::path::Path;
use std::{fs, io::Write, process::Command};

use anyhow::{Context, Result, ensure};
use chrono::Local;
use crossterm::style::Stylize;
use taskchampion::{Status, Task, Uuid};
use terminal::{Buffer, Rect, border, build_row};

use crate::project::Project;
use crate::widgets::ContainerWidget;
use crate::widgets::Widget;

pub fn task_title(task: &Task) -> &str {
    task.get_description().lines().next().unwrap_or_default()
}

pub fn edit_description(
    state_dir: &Path,
    task: &Task,
    edit_command: &str,
) -> Result<Option<String>> {
    let path = state_dir.join("task.edit");
    let mut file = fs::File::create_new(&path).context("creating task.edit")?;
    let original = task.get_description();
    let edited = (|| {
        file.write_all(original.as_bytes())
            .context("writing task.edit")?;
        drop(file);
        let status = Command::new(edit_command)
            .arg(&path)
            .status()
            .with_context(|| format!("starting {edit_command}"))?;
        ensure!(status.success(), "{edit_command} failed: {status}");
        fs::read_to_string(&path).context("reading task.edit")
    })();
    let cleanup = fs::remove_file(&path);
    // TODO: Should we maybe ignore the first line since we provide "Rename"?
    let description = edited?;
    cleanup.context("removing task.edit")?;
    Ok((description != original).then_some(description))
}

#[derive(Clone)]
pub struct TaskContainer {
    tasks: Vec<Task>,
    selected: usize,
    focused: bool,
}

impl TaskContainer {
    pub fn new(focused: bool) -> Self {
        TaskContainer {
            tasks: Vec::new(),
            selected: 0,
            focused,
        }
    }

    pub fn set_project(&mut self, project: Option<&Project>, task_uuid: Option<Uuid>) {
        self.tasks = if let Some(project) = project {
            project.tasks.clone()
        } else {
            Vec::new()
        };
        self.selected = task_uuid
            .and_then(|uuid| self.tasks.iter().position(|task| task.get_uuid() == uuid))
            .unwrap_or_else(|| self.selected.min(self.tasks.len().saturating_sub(1)));
    }

    pub fn selected(&self) -> Option<&Task> {
        self.tasks.get(self.selected)
    }
}

impl ContainerWidget for TaskContainer {
    fn move_up(&mut self) {
        if !self.tasks.is_empty() {
            if self.selected != 0 {
                self.selected -= 1;
            } else {
                self.selected = self.tasks.len() - 1;
            }
        }
    }

    fn move_down(&mut self) {
        if !self.tasks.is_empty() {
            if self.selected != (self.tasks.len() - 1) {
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

impl Widget for TaskContainer {
    fn rect(&self, available_area: &Rect) -> Rect {
        available_area.clone()
    }

    fn render(&self, buffer: &mut Buffer, available_area: &Rect) {
        // The preview needs an interior row in addition to its two border rows.
        let area = self.rect(available_area);
        let (mut task_list_area, description_area) = if area.height >= 7 {
            let (list, description) = area.split_by_height();
            (list, Some(description))
        } else {
            (area, None)
        };
        // Draw border for tasks
        border(
            buffer,
            &mut task_list_area,
            self.is_focused(),
            String::from("Tasks"),
            None,
            None,
        );

        let done_column_space: usize = 10;
        let created_at_column_space: usize = 19;
        let title_column_space =
            usize::from(task_list_area.width) - created_at_column_space - done_column_space;

        // Draw header
        let header = build_row(vec![
            ("Title", title_column_space),
            ("Done", done_column_space),
            ("Created At", created_at_column_space),
        ]);
        buffer.write_string(
            &task_list_area,
            task_list_area.x,
            task_list_area.y,
            header.bold(),
        );

        // Draw tasks
        let visible_rows = usize::from(task_list_area.height.saturating_sub(1));
        for (i, task) in self.tasks.iter().take(visible_rows).enumerate() {
            let done = task.get_status() == Status::Completed;
            let created_at = task
                .get_entry()
                .map(|date| {
                    date.with_timezone(&Local)
                        .format("%d.%m.%Y %H:%M:%S")
                        .to_string()
                })
                .unwrap_or_default();
            let mut styled_task = build_row(vec![
                (task_title(task), title_column_space - 1),
                ("", 1),
                (&done.to_string(), done_column_space),
                (&created_at, created_at_column_space),
            ]);

            styled_task = if done {
                styled_task.green()
            } else {
                styled_task.yellow()
            };

            if i == self.selected && self.focused {
                styled_task = styled_task.black().on_white();
            }

            buffer.write_string(
                &task_list_area,
                task_list_area.x,
                task_list_area.y + 1 + i as u16,
                styled_task,
            );
        }

        let Some(mut description_area) = description_area else {
            return;
        };

        border(
            buffer,
            &mut description_area,
            false,
            String::from("Description"),
            None,
            None,
        );
        if !self.focused {
            return;
        }
        let Some(task) = self.tasks.get(self.selected) else {
            return;
        };
        // TODO: Don't truncate and make this not just a preview but a scrollable area
        for (i, line) in task
            .get_description()
            .lines()
            .skip(1)
            .take(usize::from(description_area.height))
            .enumerate()
        {
            buffer.write_string(
                &description_area,
                description_area.x,
                description_area.y + i as u16,
                line.to_owned().reset(),
            );
        }
    }
}
