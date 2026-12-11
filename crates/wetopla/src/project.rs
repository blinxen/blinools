use crate::widgets::ContainerWidget;
use crossterm::style::Stylize;
use taskchampion::{Task, Uuid};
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

pub struct ProjectContainer {
    projects: Vec<Project>,
    selected: usize,
    focused: bool,
    offset: usize,
}

impl ProjectContainer {
    pub fn new(projects: Vec<Project>) -> Self {
        Self {
            projects,
            selected: 0,
            focused: true,
            offset: 0,
        }
    }

    pub fn current_project(&self) -> Option<&Project> {
        self.projects.get(self.selected)
    }

    pub fn set_projects(&mut self, projects: Vec<Project>, task_uuid: Option<Uuid>) {
        let project_to_select = task_uuid.and_then(|uuid| {
            projects
                .iter()
                .position(|project| project.tasks.iter().any(|task| task.get_uuid() == uuid))
        });
        let current_project_name = self.current_project().map(|project| &project.name);
        self.selected = project_to_select
            .or_else(|| {
                // fallback to previously selected project if the task_uuid could not give us a
                // project to select
                let name = current_project_name?;
                projects.iter().position(|project| &project.name == name)
            })
            .unwrap_or_else(|| self.selected.min(projects.len().saturating_sub(1)));
        self.projects = projects;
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

impl ProjectContainer {
    pub fn render(&mut self, buffer: &mut Buffer, available_area: &Rect) {
        let mut area = available_area.clone();
        border(
            buffer,
            &mut area,
            self.is_focused(),
            String::from("Projects"),
            None,
            None,
        );
        let height = usize::from(area.height);
        let min_offset = (self.selected + 1)
            .saturating_sub(height)
            .min(self.selected);
        self.offset = self
            .offset
            .clamp(min_offset, self.selected)
            .min(self.projects.len().saturating_sub(height));

        for (i, project) in self
            .projects
            .iter()
            .skip(self.offset)
            .take(height)
            .enumerate()
        {
            let count = format!(" ({})", project.tasks.len());
            let width = usize::from(area.width).saturating_sub(count.len());
            let title: String = project.title().chars().take(width).collect();
            let mut styled_project = format!("{title:<width$}{count}").stylize();
            if self.offset + i == self.selected {
                styled_project = if self.focused {
                    styled_project.reverse()
                } else {
                    styled_project.bold()
                };
            }
            buffer.write_string(&area, area.x, area.y + i as u16, styled_project);
        }
    }
}
