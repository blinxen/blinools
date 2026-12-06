use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use terminal::{Buffer, Rect, Session, build_row};

use anyhow::Context;
use blinools_config::wetopla::Config;

use crate::event_loop::{Event, EventLoop};
use crate::project::ProjectContainer;
use crate::task::{Task, TaskContainer};
use crate::widgets::Widget;
use crate::widgets::line_input::LineInput;
use crate::widgets::message_box::MessageBox;
use crate::widgets::{ContainerWidget, PopupWidget};
use crossterm::event::Event as CrosstermEvent;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use crossterm::style::StyledContent;
use crossterm::style::Stylize;

const MAX_LOG_DURATION: u8 = 3;

#[derive(Debug, PartialEq)]
pub enum InputMode {
    Normal,
    Insert,
    Rename,
    Delete,
    Save,
    Quit,
}

// App holds the state of the application
pub struct TodoApp<'a> {
    session: &'a mut Session,
    data_directory: PathBuf,
    config: Config,
    // Current input mode
    input_mode: InputMode,
    // Container that will manage and display all projects
    projects: ProjectContainer,
    // Container that will manage and display all tasks of a project
    tasks: TaskContainer,
    // Bool that stores whether the user wants to quit
    // the application or not
    quit: bool,
    // Log message that is written at the bottom
    log_message: String,
    // Counter that keeps track of the duration of the current log message
    log_message_duration: u8,
    // Whether the current state was modified
    dirty: bool,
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
        data_directory: PathBuf,
        mut projects: ProjectContainer,
        config: Config,
        session: &'a mut Session,
    ) -> Self {
        projects.set_focus(true);
        let mut tasks = TaskContainer::new(false);
        tasks.set_project(projects.current_project());
        Self {
            data_directory,
            config,
            input_mode: InputMode::Normal,
            projects,
            tasks,
            quit: false,
            log_message: String::new(),
            log_message_duration: 0,
            dirty: false,
            message_box: MessageBox::new(),
            line_input: LineInput::new(),
            event_loop: EventLoop::start(),
            buffer: Buffer::new(session.size().expect("Could not determine terminal size")),
            session,
        }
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
                    self.handle_key_event(&key).await;

                    if self.input_mode == InputMode::Save
                        || self.input_mode == InputMode::Quit
                        || self.input_mode == InputMode::Delete
                    {
                        self.message_box.process_input(&key);
                    } else if self.input_mode == InputMode::Insert
                        || self.input_mode == InputMode::Rename
                    {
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
            InputMode::Insert => build_row(vec![("INSERT", length as usize)])
                .black()
                .on_green(),
            InputMode::Rename => build_row(vec![("RENAME", length as usize)])
                .black()
                .on_red(),
            InputMode::Save => build_row(vec![("SAVE", length as usize)])
                .black()
                .on_magenta(),
            InputMode::Quit => build_row(vec![("QUIT", length as usize)]).black().on_grey(),
            InputMode::Delete => build_row(vec![("DELETE", length as usize)])
                .black()
                .on_grey(),
        }
    }

    fn render(&mut self) -> Result<(), std::io::Error> {
        // An area where the application will be drawn
        // This is normally the whole teminal size
        let area = self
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

        // Display projects
        let projects_area = Rect {
            x: area.x,
            y: area.y,
            width: (area.width as f32 * 0.20) as u16,
            height: area.height - 2,
        };
        self.projects.render(&mut self.buffer, &projects_area);

        // Display tasks
        let tasks_area = Rect {
            x: projects_area.width,
            y: projects_area.y,
            width: area.width - projects_area.width,
            height: projects_area.height,
        };
        self.tasks.render(&mut self.buffer, &tasks_area);

        // Draw mode
        self.buffer
            .write_string(&area, area.x, area.height - 2, self.mode(area.width));

        // Draw log line
        self.buffer.write_string(
            &area,
            area.x,
            area.height - 1,
            build_row(vec![(&self.log_message, area.width as usize - 2)]),
        );

        if self.input_mode == InputMode::Save
            || self.input_mode == InputMode::Quit
            || self.input_mode == InputMode::Delete
        {
            self.message_box.render(&mut self.buffer, &area);
        }

        if self.input_mode == InputMode::Insert || self.input_mode == InputMode::Rename {
            self.line_input.render(&mut self.buffer, &area);
        }

        // Write to stdout
        self.buffer.flush()?;

        Ok(())
    }

    async fn handle_key_event(&mut self, key: &KeyEvent) {
        // Handle keys with modifiers
        if self.input_mode == InputMode::Normal
            && self.dirty
            && matches!(
                key,
                KeyEvent {
                    code: KeyCode::Char('s'),
                    modifiers: KeyModifiers::CONTROL,
                    ..
                }
            )
        {
            self.input_mode = InputMode::Save;
            self.message_box
                .set_question("Are you sure that you want to save?");
        }

        // Handle keys without modifier
        match self.input_mode {
            InputMode::Normal => match key.code {
                KeyCode::Char('q') => {
                    if self.dirty {
                        self.input_mode = InputMode::Quit;
                        self.message_box
                            .set_question("Do you want to save your changes before quitting?");
                    } else {
                        self.quit = true
                    }
                }
                KeyCode::Char('i') => self.input_mode = InputMode::Insert,
                KeyCode::Char('d') if self.tasks.is_focused() => {
                    if let Some(task) = self.selected_task_mut() {
                        task.done = !task.done;
                        self.dirty = true;
                        self.update_tasks();
                    }
                }
                KeyCode::Char('e') if self.tasks.is_focused() => {
                    if let Some(index) = self.tasks.selected() {
                        self.edit_task(index).await;
                    }
                }
                KeyCode::Char('r') => {
                    let title = if self.projects.is_focused() {
                        self.projects
                            .current_project()
                            .map(|project| &project.title)
                    } else {
                        self.selected_task_mut().map(|task| &task.title)
                    };
                    if let Some(title) = title.cloned() {
                        self.input_mode = InputMode::Rename;
                        self.line_input.set_value(title);
                    }
                }
                KeyCode::Up => {
                    if self.projects.is_focused() {
                        self.projects.move_up();
                        self.update_tasks();
                    } else {
                        self.tasks.move_up();
                    }
                }
                KeyCode::Down => {
                    if self.projects.is_focused() {
                        self.projects.move_down();
                        self.update_tasks();
                    } else {
                        self.tasks.move_down();
                    }
                }
                KeyCode::Enter => {
                    if self.projects.is_focused() && self.projects.current_project().is_some() {
                        self.projects.set_focus(false);
                        self.tasks.set_focus(true);
                    }
                }
                KeyCode::Esc => {
                    if self.tasks.is_focused() {
                        self.projects.set_focus(true);
                        self.tasks.set_focus(false);
                    }
                }
                KeyCode::Delete => {
                    let can_delete = if self.projects.is_focused() {
                        self.projects.current_project().is_some()
                    } else {
                        self.selected_task_mut().is_some()
                    };
                    if can_delete {
                        self.input_mode = InputMode::Delete;
                        self.message_box
                            .set_question("Are you sure that you want to delete?");
                    }
                }
                _ => {}
            },
            InputMode::Insert => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                    self.line_input.close();
                }
                KeyCode::Enter => {
                    // Min project / task title is 3
                    if self.line_input.value().len() > 3 {
                        self.input_mode = InputMode::Normal;
                        self.dirty = true;

                        if self.projects.is_focused() {
                            // Add project to projects list
                            self.projects.add_project(self.line_input.value());
                        } else if let Some(current_project) = self.projects.current_project() {
                            // Add task to project and open editor to write the content of the task
                            let index = current_project.tasks.len();
                            current_project.add_task(self.line_input.value());
                            self.edit_task(index).await;
                        }
                        self.update_tasks();
                        self.line_input.close();
                    } else {
                        self.log("Minimum number of characters is 3");
                    }
                }
                _ => {}
            },
            InputMode::Rename => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                    self.line_input.close();
                }
                KeyCode::Enter => {
                    // Min project / task title is 3
                    let title = self.line_input.value();
                    if title.len() > 3 {
                        self.input_mode = InputMode::Normal;

                        if self.projects.is_focused() {
                            if let Some(project) = self.projects.current_project() {
                                project.title = title;
                                self.dirty = true;
                            }
                        } else if let Some(task) = self.selected_task_mut() {
                            task.title = title;
                            self.dirty = true;
                            self.update_tasks();
                        }
                        self.line_input.close();
                    } else {
                        self.log("Minimum number of characters is 3");
                    }
                }
                _ => {}
            },
            InputMode::Delete => match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;

                    if key.code == KeyCode::Enter
                        && self.message_box.accepted()
                        && self.projects.current_project().is_some()
                    {
                        if self.projects.is_focused() {
                            self.projects.remove_selected_project();
                            self.dirty = true;
                        } else if let Some(index) = self.tasks.selected() {
                            self.dirty |= self
                                .projects
                                .current_project()
                                .is_some_and(|project| project.remove_selected_task(index));
                        }
                        self.update_tasks();
                    }

                    self.message_box.close();
                }
                _ => {}
            },
            InputMode::Save => match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;

                    if key.code == KeyCode::Enter && self.message_box.accepted() {
                        self.save();
                    }

                    self.message_box.close();
                }
                _ => {}
            },
            InputMode::Quit => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                    self.message_box.close();
                }
                KeyCode::Enter => {
                    if self.message_box.accepted() {
                        self.save();
                    }
                    self.quit = true;
                }
                _ => {}
            },
        }
    }

    fn log(&mut self, message: &str) {
        self.log_message = message.to_owned();
        self.log_message_duration = 0;
    }

    async fn edit_task(&mut self, task_index: usize) {
        let Some(project) = self.projects.current_project() else {
            return;
        };
        if task_index >= project.tasks.len() {
            return;
        }

        // Cancel event loop
        // We cancel it because we will temporarily leave the application and enter
        // the external text editor
        self.event_loop.abort.cancel();
        // Wait until all tasks are finished
        loop {
            if self.event_loop.event_rx.recv().await.is_none() {
                break;
            }
        }
        // Reset buffers since we are leaving the current screen which invalidates the buffer state
        self.buffer.reset();
        self.session
            .suspend()
            .expect("Error occured when trying to restore the previous state of the terminal!");
        let result = project.edit_task(task_index, &self.data_directory, &self.config.edit_command);
        self.session
            .resume()
            .expect("Error occured when trying to prepare the terminal for the application!");
        // Restart event loop after entering the application
        self.event_loop = EventLoop::start();
        match result {
            Ok(changed) => self.dirty |= changed,
            Err(error) => self.log(&error),
        }
        self.update_tasks();
    }

    fn selected_task_mut(&mut self) -> Option<&mut Task> {
        let index = self.tasks.selected()?;
        let project = self.projects.current_project()?;
        project.tasks.get_mut(index)
    }

    // Update tasks in task container
    fn update_tasks(&mut self) {
        self.tasks.set_project(self.projects.current_project());
    }

    fn save(&mut self) {
        blinools_config::create_dir(&self.data_directory).unwrap();
        // Open / create data file
        let data_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(self.data_directory.join("data.json"));
        // Only try to write if file could be created or exists
        if let Ok(data_file) = data_file {
            serde_json::to_writer(data_file, &self.projects)
                .or_else(|x| {
                    // Print error to log bar
                    self.log(&x.to_string());
                    Ok::<(), ()>(())
                })
                .unwrap();
            self.log("Saved");
        } else {
            self.log(&data_file.err().unwrap().to_string());
        }

        self.dirty = false;
    }
}

pub fn load_projects(data_directory: &Path) -> anyhow::Result<ProjectContainer> {
    let data_file = data_directory.join("data.json");
    let file = match File::open(&data_file) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(ProjectContainer::new(true));
        }
        Err(error) => {
            return Err(error).with_context(|| format!("opening {}", data_file.display()));
        }
    };
    serde_json::from_reader(file)
        .with_context(|| format!("reading projects from {}", data_file.display()))
}
