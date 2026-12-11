use std::path::Path;
use std::{fs, io::Write, process::Command};

use anyhow::{Context, Result, ensure};
use chrono::Local;
use crossterm::style::Stylize;
use taskchampion::{Status, Task};
use terminal::{Buffer, Rect, border};

use crate::project::Project;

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

enum ListRow<'a> {
    ProjectHeading(&'a str),
    Task(&'a Task),
}

#[derive(Default)]
pub struct TaskPane {
    offset: usize,
}

impl TaskPane {
    pub fn render(
        &mut self,
        buffer: &mut Buffer,
        available_area: &Rect,
        projects: &[Project],
        selected_project: usize,
        selected_task: usize,
        focused: bool,
    ) {
        let task = projects
            .get(selected_project)
            .and_then(|project| project.tasks.get(selected_task));
        let area = available_area.clone();
        let (mut task_list_area, description_area) = if area.height >= 9 && task.is_some() {
            let (list, description) = area.split_by_height();
            (list, Some(description))
        } else {
            (area, None)
        };
        // Draw border for tasks
        border(
            buffer,
            &mut task_list_area,
            focused,
            String::from("Tasks"),
            None,
            None,
        );

        if projects.is_empty() {
            buffer.write_string(
                &task_list_area,
                task_list_area.x,
                task_list_area.y,
                String::from("No tasks").stylize(),
            );
            return;
        }

        let selected_project_heading_row: usize = projects[..selected_project]
            .iter()
            .map(|project| project.tasks.len() + 1)
            .sum();
        let first_task_row = selected_project_heading_row + 1;
        let selected_row = if focused {
            first_task_row + selected_task
        } else {
            selected_project_heading_row
        };

        let row_count: usize = projects.iter().map(|project| project.tasks.len() + 1).sum();
        let height = usize::from(task_list_area.height);
        let (top_row_to_show, bottom_row_to_show) = if selected_row <= first_task_row && height > 1
        {
            (selected_project_heading_row, first_task_row)
        } else {
            (selected_row, selected_row)
        };
        let min_offset = (bottom_row_to_show + 1)
            .saturating_sub(height)
            .min(top_row_to_show);
        self.offset = self
            .offset
            .clamp(min_offset, top_row_to_show)
            .min(row_count.saturating_sub(height));

        let rows = projects.iter().flat_map(|project| {
            let heading = std::iter::once(ListRow::ProjectHeading(project.title()));
            let tasks = project.tasks.iter().map(ListRow::Task);
            heading.chain(tasks)
        });
        for (index, row) in rows.skip(self.offset).take(height).enumerate() {
            let y = task_list_area.y + index as u16;
            let selected = self.offset + index == selected_row;
            match row {
                ListRow::ProjectHeading(title) => {
                    let heading = title.to_owned().bold();
                    let heading = if selected { heading.reverse() } else { heading };
                    buffer.write_string(&task_list_area, task_list_area.x, y, heading);
                }
                ListRow::Task(task) => render_task_row(buffer, &task_list_area, y, task, selected),
            }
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
        if !focused {
            return;
        }
        let Some(task) = task else {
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
