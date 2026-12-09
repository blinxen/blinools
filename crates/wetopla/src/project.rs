use crate::widgets::{ContainerWidget, Widget};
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
}

impl ProjectContainer {
    pub fn new(projects: Vec<Project>) -> Self {
        Self {
            projects,
            selected: 0,
            focused: true,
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
            let mut styled_project = format!("{i}: {:title_width$}", project.title()).white();

            if i == self.selected {
                styled_project = styled_project.black().on_white();
            }
            buffer.write_string(&area, area.x, area.y + i as u16, styled_project);
        }
    }
}
