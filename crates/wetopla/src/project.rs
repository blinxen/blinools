use crossterm::style::Stylize;
use taskchampion::Task;
use terminal::{Buffer, Rect, border};

pub struct Project {
    pub name: Option<String>,
    pub tasks: Vec<Task>,
}

impl Project {
    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or("(No project)")
    }
}

#[derive(Default)]
pub struct ProjectPane {
    offset: usize,
}

impl ProjectPane {
    pub fn render(
        &mut self,
        buffer: &mut Buffer,
        available_area: &Rect,
        projects: &[Project],
        selected: usize,
        focused: bool,
    ) {
        let mut area = available_area.clone();
        border(
            buffer,
            &mut area,
            focused,
            String::from("Projects"),
            None,
            None,
        );
        let height = usize::from(area.height);
        let min_offset = (selected + 1).saturating_sub(height).min(selected);
        self.offset = self
            .offset
            .clamp(min_offset, selected)
            .min(projects.len().saturating_sub(height));

        for (i, project) in projects.iter().skip(self.offset).take(height).enumerate() {
            let count = format!(" ({})", project.tasks.len());
            let width = usize::from(area.width).saturating_sub(count.len());
            let title: String = project.title().chars().take(width).collect();
            let mut styled_project = format!("{title:<width$}{count}").stylize();
            if self.offset + i == selected {
                styled_project = if focused {
                    styled_project.reverse()
                } else {
                    styled_project.bold()
                };
            }
            buffer.write_string(&area, area.x, area.y + i as u16, styled_project);
        }
    }
}
