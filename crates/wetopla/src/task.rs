use std::path::Path;
use std::{fs, io::Write, process::Command};

use anyhow::{Context, Result, ensure};
use chrono::Local;
use crossterm::style::Stylize;
use taskchampion::{Status, Task, Uuid};
use terminal::{Buffer, Rect, border};

use crate::project::Project;
use crate::widgets::ContainerWidget;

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
    offset: usize,
}

impl TaskContainer {
    pub fn new(focused: bool) -> Self {
        TaskContainer {
            tasks: Vec::new(),
            selected: 0,
            focused,
            offset: 0,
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

impl TaskContainer {
    pub fn render(&mut self, buffer: &mut Buffer, available_area: &Rect) {
        let area = available_area.clone();
        let (mut task_list_area, description_area) =
            if area.height >= 9 && self.selected().is_some() {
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

        if self.tasks.is_empty() {
            buffer.write_string(
                &task_list_area,
                task_list_area.x,
                task_list_area.y,
                String::from("No tasks").stylize(),
            );
            return;
        }

        let height = usize::from(task_list_area.height);
        let min_offset = (self.selected + 1)
            .saturating_sub(height)
            .min(self.selected);
        self.offset = self
            .offset
            .clamp(min_offset, self.selected)
            .min(self.tasks.len().saturating_sub(height));

        for (row, task) in self.tasks.iter().skip(self.offset).take(height).enumerate() {
            let y = task_list_area.y + row as u16;
            let selected = self.focused && self.offset + row == self.selected;
            render_task_row(buffer, &task_list_area, y, task, selected);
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
        if let Some(date) = task.get_entry() {
            let created = date.with_timezone(&Local).format("Created %Y-%m-%d %H:%M");
            buffer.write_string(
                &description_area,
                description_area.x,
                description_area.y,
                created.to_string().stylize(),
            );
            description_area.y += 1;
            description_area.height -= 1;
        }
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

fn render_task_row(buffer: &mut Buffer, area: &Rect, y: u16, task: &Task, selected: bool) {
    let status_indent = 1;
    let title_gap = 2;
    let status = if task.get_status() == Status::Completed {
        String::from("[x] Done").green()
    } else {
        String::from("[ ] Open").stylize()
    };
    let title_offset = status_indent + status.content().chars().count() as u16 + title_gap;
    buffer.write_string(area, area.x + status_indent, y, status);

    let title_width = usize::from(area.width.saturating_sub(title_offset));
    let title: String = task_title(task).chars().take(title_width).collect();
    let title = format!("{title:<title_width$}").stylize();
    let title = if selected { title.reverse() } else { title };
    buffer.write_string(area, area.x + title_offset, y, title);
}
