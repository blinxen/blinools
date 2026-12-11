use std::path::PathBuf;

use chrono::{Local, Weekday};
use taskchampion::{Task, Uuid};
use terminal::{Buffer, Rect, Session, build_row};

use anyhow::Context;
use config::wetopla::Config;

use crate::event_loop::{Event, EventLoop};
use crate::project::{Project, ProjectPane};
use crate::task::{self, TaskPane, task_title};
use crate::task_store::TaskStore;
use crate::widgets::PopupWidget;
use crate::widgets::Widget;
use crate::widgets::help;
use crate::widgets::line_input::LineInput;
use crate::widgets::message_box::MessageBox;
use crossterm::event::Event as CrosstermEvent;
use crossterm::event::{KeyCode, KeyEvent};
use crossterm::style::StyledContent;
use crossterm::style::Stylize;

const MAX_LOG_DURATION: u8 = 3;

#[derive(Debug, PartialEq)]
pub enum InputMode {
    Normal,
    InsertProject,
    // InserTask contains the project for which we are inserting a task into
    InsertTask(Option<String>),
    Rename,
    Delete,
    Help,
}

// App holds the state of the application
pub struct TodoApp<'a> {
    session: &'a mut Session,
    task_store: TaskStore,
    config: Config,
    state_dir: PathBuf,
    // Current input mode
    input_mode: InputMode,
    projects: Vec<Project>,
    selected_project: usize,
    selected_task: usize,
    tasks_focused: bool,
    project_pane: ProjectPane,
    task_pane: TaskPane,
    // Bool that stores whether the user wants to quit
    // the application or not
    quit: bool,
    // Log message that is written at the bottom
    log_message: String,
    // Counter that keeps track of the duration of the current log message
    log_message_duration: u8,
    // Message box widget
    message_box: MessageBox,
    // Line input wideget
    line_input: LineInput,
    // Event loop that controls draw and crossterm key events
    event_loop: EventLoop,
    buffer: Buffer,
}

impl<'a> TodoApp<'a> {
    pub fn new(
        projects: Vec<Project>,
        task_store: TaskStore,
        config: Config,
        session: &'a mut Session,
        state_dir: PathBuf,
    ) -> Self {
        let another_session_open = task_store.another_session_open;
        let mut app = Self {
            task_store,
            config,
            state_dir,
            input_mode: InputMode::Normal,
            projects,
            selected_project: 0,
            selected_task: 0,
            tasks_focused: false,
            project_pane: ProjectPane::default(),
            task_pane: TaskPane::default(),
            quit: false,
            log_message: String::new(),
            log_message_duration: 0,
            message_box: MessageBox::new(),
            line_input: LineInput::new(),
            event_loop: EventLoop::start(),
            buffer: Buffer::new(session.size().expect("Could not determine terminal size")),
            session,
        };
        if another_session_open {
            app.log("Another Wetopla session is already open for this database");
        }
        app
    }

    // Main loop
    pub async fn run(&mut self) -> Result<(), std::io::Error> {
        loop {
            match self.event_loop.event_rx.recv().await {
                Some(Event::Draw) => {
                    if self.log_message_duration > MAX_LOG_DURATION {
                        self.log_message = String::new();
                    }
                    // Increment log duration
                    if !self.log_message.is_empty() {
                        self.log_message_duration += 1;
                    }
                }
                Some(Event::Key(CrosstermEvent::Key(key))) => {
                    if let Err(error) = self.handle_key_event(&key).await {
                        self.log(&format!("{error:#}"));
                    }

                    if self.input_mode == InputMode::Delete {
                        self.message_box.process_input(&key);
                    } else if self.input_prompt().is_some() {
                        self.line_input.process_input(&key);
                    }
                }
                _ => {}
            };

            // Render app in terminal
            self.render()?;

            if self.quit {
                break;
            }
        }

        Ok(())
    }

    fn mode(&self, length: u16) -> StyledContent<String> {
        match self.input_mode {
            InputMode::Normal => build_row(vec![("INPUT", length as usize)])
                .black()
                .on_cyan(),
            InputMode::InsertProject | InputMode::InsertTask(_) => {
                build_row(vec![("INSERT", length as usize)])
                    .black()
                    .on_green()
            }
            InputMode::Rename => build_row(vec![("RENAME", length as usize)])
                .black()
                .on_red(),
            InputMode::Delete => build_row(vec![("DELETE", length as usize)])
                .black()
                .on_grey(),
            InputMode::Help => build_row(vec![("HELP", length as usize)]).reverse(),
        }
    }

    fn render(&mut self) -> Result<(), std::io::Error> {
        // An area where the application will be drawn
        // This is normally the whole teminal size
        let mut area = self
            .session
            .size()
            .expect("Could not determine terminal size");
        self.buffer.resize(&area);

        if area.width < 80 || area.height < 8 {
            if area.width > 0 && area.height > 0 {
                self.buffer.write_string(
                    &area,
                    area.x,
                    area.y,
                    "Resize terminal to at least 80x8".to_owned().yellow(),
                );
            }
            return self.buffer.flush();
        }

        // Header
        let today = Local::now().date_naive();
        let week = today.week(Weekday::Mon);
        let header = format!(
            "{}  |  Week {}  |  {} – {}",
            today.format("%A"),
            today.format("%V"),
            week.first_day().format("%b %-d"),
            week.last_day().format("%b %-d")
        );
        self.buffer
            .write_string(&area, area.x, area.y, header.bold());
        area.y += 1;
        area.height -= 1;

        // Display projects
        let projects_area = Rect {
            x: area.x,
            y: area.y,
            width: (area.width as f32 * 0.20) as u16,
            height: area.height - 2,
        };
        self.project_pane.render(
            &mut self.buffer,
            &projects_area,
            &self.projects,
            self.selected_project,
            !self.tasks_focused,
        );

        // Display tasks
        let tasks_area = Rect {
            x: projects_area.width,
            y: projects_area.y,
            width: area.width - projects_area.width,
            height: projects_area.height,
        };
        self.task_pane.render(
            &mut self.buffer,
            &tasks_area,
            &self.projects,
            self.selected_project,
            self.selected_task,
            self.tasks_focused,
        );

        let bottom = area.y + area.height;
        // Draw mode
        self.buffer
            .write_string(&area, area.x, bottom - 2, self.mode(area.width));

        // Draw log line
        self.buffer.write_string(
            &area,
            area.x,
            bottom - 1,
            build_row(vec![(&self.log_message, area.width as usize - 2)]),
        );

        if self.input_mode == InputMode::Delete {
            self.message_box.render(&mut self.buffer, &area);
        }

        if let Some(prompt) = self.input_prompt() {
            self.line_input.set_prompt(prompt);
            self.line_input.render(&mut self.buffer, &area);
        }

        if self.input_mode == InputMode::Help {
            help::render(&mut self.buffer, &area, self.tasks_focused);
        }

        // Write to stdout
        self.buffer.flush()?;

        Ok(())
    }

    fn input_prompt(&self) -> Option<&'static str> {
        match self.input_mode {
            InputMode::InsertProject => Some("Project name (empty for no project)"),
            InputMode::InsertTask(_) => Some("Task title"),
            InputMode::Rename => Some("New title"),
            _ => None,
        }
    }

    async fn handle_key_event(&mut self, key: &KeyEvent) -> anyhow::Result<()> {
        match self.input_mode {
            InputMode::Normal => match key.code {
                KeyCode::Char('q') => self.quit = true,
                KeyCode::Char('i') => {
                    if !self.tasks_focused {
                        self.input_mode = InputMode::InsertProject;
                    } else if let Some(project) = self.current_project() {
                        self.input_mode = InputMode::InsertTask(project.name.clone());
                    }
                }
                KeyCode::Char('d') if self.tasks_focused => {
                    if let Some(task) = self
                        .projects
                        .get(self.selected_project)
                        .and_then(|project| project.tasks.get(self.selected_task))
                    {
                        self.task_store.toggle_done(task).await?;
                        self.refresh_from_store(Some(task.get_uuid())).await?;
                    }
                }
                KeyCode::Char('e') if self.tasks_focused => {
                    if let Some(task) = self.current_task().cloned() {
                        self.edit_task(task).await?;
                    }
                }
                KeyCode::Char('r') => {
                    let title = if !self.tasks_focused {
                        self.current_project()
                            .map(|project| project.name.clone().unwrap_or_default())
                    } else {
                        self.current_task().map(|task| task_title(task).to_owned())
                    };
                    if let Some(title) = title {
                        self.input_mode = InputMode::Rename;
                        self.line_input.set_value(title);
                    }
                }
                KeyCode::Char('R') => {
                    let task_uuid = self.current_task().map(Task::get_uuid);
                    self.refresh_from_store(task_uuid).await?;
                    self.log("Tasks have been refreshed!");
                }
                KeyCode::Up | KeyCode::Down => self.move_selection(key.code == KeyCode::Down),
                KeyCode::Char('?') => self.input_mode = InputMode::Help,
                KeyCode::Enter if self.current_project().is_some() => self.tasks_focused = true,
                KeyCode::Esc => self.tasks_focused = false,
                KeyCode::Delete => {
                    let question = if !self.tasks_focused {
                        self.current_project().map(|project| {
                            let count = project.tasks.len();
                            format!("Delete all {count} task(s) in {}?", project.title())
                        })
                    } else {
                        self.current_task()
                            .map(|task| format!("Delete {}?", task_title(task)))
                    };
                    if let Some(question) = question {
                        self.input_mode = InputMode::Delete;
                        self.message_box.set_question(&question);
                    }
                }
                _ => {}
            },
            InputMode::Help => match key.code {
                KeyCode::Esc | KeyCode::Char('?') => self.input_mode = InputMode::Normal,
                _ => {}
            },
            InputMode::InsertProject => match key.code {
                KeyCode::Esc => self.close_input(),
                KeyCode::Enter => {
                    let name = self.line_input.value();
                    let name = name.trim();
                    self.input_mode =
                        InputMode::InsertTask((!name.is_empty()).then(|| name.to_owned()));
                    self.line_input.set_value(String::new());
                }
                _ => {}
            },
            InputMode::InsertTask(ref project) => match key.code {
                KeyCode::Esc => self.close_input(),
                KeyCode::Enter => {
                    let title = self.line_input.value();
                    if title.trim().is_empty() {
                        self.log("Enter a task title");
                        return Ok(());
                    }
                    let uuid = self
                        .task_store
                        .add(title.trim(), project.as_deref())
                        .await?;
                    self.close_input();
                    self.refresh_from_store(Some(uuid)).await?;
                    if let Some(task) = self
                        .current_task()
                        .filter(|task| task.get_uuid() == uuid)
                        .cloned()
                    {
                        self.edit_task(task).await?;
                    }
                }
                _ => {}
            },
            InputMode::Rename => match key.code {
                KeyCode::Esc => self.close_input(),
                KeyCode::Enter => {
                    let title = self.line_input.value();
                    let title = title.trim();
                    if title.is_empty() {
                        self.log("Enter a title");
                        return Ok(());
                    }
                    self.close_input();
                    let project = self.projects.get(self.selected_project);
                    if !self.tasks_focused {
                        if let Some(project) = project {
                            let task_uuid = project.tasks.first().map(Task::get_uuid);
                            self.task_store.rename_project(project, title).await?;
                            self.refresh_from_store(task_uuid).await?;
                        }
                    } else if let Some(task) =
                        project.and_then(|project| project.tasks.get(self.selected_task))
                    {
                        self.task_store.rename_task(task, title).await?;
                        self.refresh_from_store(Some(task.get_uuid())).await?;
                    }
                }
                _ => {}
            },
            InputMode::Delete => match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;
                    let confirmed = key.code == KeyCode::Enter && self.message_box.accepted();
                    self.message_box.close();
                    if confirmed {
                        let tasks = self
                            .projects
                            .get(self.selected_project)
                            .and_then(|project| {
                                if self.tasks_focused {
                                    project
                                        .tasks
                                        .get(self.selected_task)
                                        .map(std::slice::from_ref)
                                } else {
                                    Some(project.tasks.as_slice())
                                }
                            });
                        if let Some(tasks) = tasks {
                            self.task_store.delete(tasks).await?;
                            self.refresh_from_store(None).await?;
                        }
                    }
                }
                _ => {}
            },
        }
        Ok(())
    }

    fn current_project(&self) -> Option<&Project> {
        self.projects.get(self.selected_project)
    }

    fn current_task(&self) -> Option<&Task> {
        self.current_project()?.tasks.get(self.selected_task)
    }

    fn move_selection(&mut self, down: bool) {
        let Some(project) = self.current_project() else {
            return;
        };
        if self.tasks_focused {
            if down && self.selected_task + 1 < project.tasks.len() {
                self.selected_task += 1;
                return;
            }
            if !down && self.selected_task > 0 {
                self.selected_task -= 1;
                return;
            }
        }

        let project_count = self.projects.len();
        self.selected_project = if down {
            (self.selected_project + 1) % project_count
        } else {
            self.selected_project
                .checked_sub(1)
                .unwrap_or(project_count - 1)
        };
        let last_task = self.projects[self.selected_project]
            .tasks
            .len()
            .saturating_sub(1);
        self.selected_task = if self.tasks_focused {
            if down { 0 } else { last_task }
        } else {
            self.selected_task.min(last_task)
        };
    }

    fn close_input(&mut self) {
        self.input_mode = InputMode::Normal;
        self.line_input.close();
    }

    fn log(&mut self, message: &str) {
        self.log_message = message.lines().next().unwrap_or_default().to_owned();
        self.log_message_duration = 0;
    }

    async fn refresh_from_store(&mut self, task_uuid: Option<Uuid>) -> anyhow::Result<()> {
        let projects = self.task_store.projects().await?;
        let task_position = task_uuid.and_then(|uuid| {
            projects
                .iter()
                .enumerate()
                .find_map(|(project_index, project)| {
                    project
                        .tasks
                        .iter()
                        .position(|task| task.get_uuid() == uuid)
                        .map(|task_index| (project_index, task_index))
                })
        });
        if let Some((project_index, task_index)) = task_position {
            self.selected_project = project_index;
            self.selected_task = task_index;
        } else {
            self.selected_project = self
                .current_project()
                .and_then(|previous| {
                    projects
                        .iter()
                        .position(|project| project.name == previous.name)
                })
                .unwrap_or_else(|| self.selected_project.min(projects.len().saturating_sub(1)));
            let task_count = projects
                .get(self.selected_project)
                .map_or(0, |project| project.tasks.len());
            self.selected_task = self.selected_task.min(task_count.saturating_sub(1));
        }
        self.projects = projects;
        if self.projects.is_empty() {
            self.tasks_focused = false;
        }
        Ok(())
    }

    async fn edit_task(&mut self, task: Task) -> anyhow::Result<()> {
        self.event_loop.abort.cancel();
        // throw all events out until we have none, we cancelled before so this should not block
        // indefinitely
        while self.event_loop.event_rx.recv().await.is_some() {}
        // prepare terminal to start external command for editing
        self.buffer.reset();
        let edit_result = self
            .session
            .suspend()
            .context("suspending the Wetopla terminal")
            .and_then(|()| {
                task::edit_description(&self.state_dir, &task, &self.config.edit_command)
            });
        self.event_loop = EventLoop::start();

        self.session.resume()?;
        if let Some(description) = edit_result? {
            self.task_store.set_description(&task, &description).await?;
            self.refresh_from_store(Some(task.get_uuid())).await?;
        }
        Ok(())
    }
}
