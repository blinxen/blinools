use std::env;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use crate::buffer::Buffer;
use crate::event_loop::{Event, EventLoop};
use crate::project::ProjectContainer;
use crate::task::TaskContainer;
use crate::terminal;
use crate::utils::Rect;
use crate::utils::build_row;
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
pub struct TodoApp {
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

impl TodoApp {
    pub fn new() -> Self {
        Self {
            input_mode: InputMode::Normal,
            projects: ProjectContainer::new(true),
            tasks: TaskContainer::new(false),
            quit: false,
            log_message: String::new(),
            log_message_duration: 0,
            dirty: false,
            message_box: MessageBox::new(),
            line_input: LineInput::new(),
            event_loop: EventLoop::start(),
            buffer: Buffer::new(terminal::size()),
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
        let area = terminal::size();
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
        if self.input_mode == InputMode::Normal {
            if let KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: KeyModifiers::CONTROL,
                ..
            } = key
            {
                if self.dirty {
                    self.input_mode = InputMode::Save;
                    self.message_box
                        .set_question("Are you sure that you want to save?");
                }
            }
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
                KeyCode::Char('d') => {
                    if self.tasks.is_focused() {
                        self.dirty = true;
                        self.projects
                            .current_project()
                            .expect("Could not retrieve currently selected project")
                            .toggle_task_done(self.tasks.selected());
                        self.update_tasks();
                    }
                }
                KeyCode::Char('e') => {
                    if self.tasks.is_focused() && self.tasks.selected() < self.tasks.len() {
                        self.edit_task(self.tasks.selected()).await;
                    }
                }
                KeyCode::Char('r') => {
                    if self.projects.current_project().is_some() {
                        if self.projects.is_focused() {
                            self.input_mode = InputMode::Rename;
                            self.line_input.set_value(
                                self.projects
                                    .current_project()
                                    .expect("Could not retrieve currently selected project")
                                    .title
                                    .clone(),
                            );
                        } else if self.tasks.len() > 0 {
                            self.input_mode = InputMode::Rename;
                            self.line_input.set_value(
                                self.projects
                                    .current_project()
                                    .expect("Could not retrieve currently selected project")
                                    .tasks[self.tasks.selected()]
                                .title
                                .clone(),
                            );
                        }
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
                    if self.projects.current_project().is_some()
                        && (self.projects.is_focused() || self.tasks.len() > 0)
                    {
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
                            current_project.add_task(self.line_input.value());
                            self.edit_task(self.tasks.len()).await;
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
                    if self.line_input.value().len() > 3 {
                        self.input_mode = InputMode::Normal;
                        self.dirty = true;

                        if self.projects.is_focused() {
                            self.projects
                                .current_project()
                                .expect("Could not retrieve currently selected project")
                                .title = self.line_input.value();
                        } else {
                            self.projects
                                .current_project()
                                .expect("Could not retrieve currently selected project")
                                .tasks[self.tasks.selected()]
                            .title = self.line_input.value();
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
                        self.dirty = true;
                        if self.projects.is_focused() {
                            self.projects.remove_selected_project();
                        } else {
                            self.projects
                                .current_project()
                                .expect("Could not retrieve currently selected project")
                                .remove_selected_task(self.tasks.selected());
                            self.update_tasks();
                        }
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
        terminal::restore_terminal()
            .expect("Error occured when trying to restore the previous state of the terminal!");
        let result = self
            .projects
            .current_project()
            .expect("Unexpected error: Task is being edited without being assigned to a project")
            .edit_task(task_index);
        terminal::prepare_terminal()
            .expect("Error occured when trying to prepare the terminal for the application!");
        // Restart event loop after entering the application
        self.event_loop = EventLoop::start();
        match result {
            Ok(changed) => self.dirty |= changed,
            Err(error) => self.log(&error),
        }
        self.update_tasks();
    }

    // Update tasks in task container
    fn update_tasks(&mut self) {
        self.tasks.set_project(self.projects.current_project());
    }

    pub fn data_directory_path() -> PathBuf {
        let home_path = env::var_os("HOME").unwrap();
        Path::new(&home_path).join(".weeklyplaner")
    }

    fn data_path(&self) -> PathBuf {
        Self::data_directory_path().join("data.json")
    }

    fn save(&mut self) {
        // Create data directory
        // If the weeklyplane directory could not be created then just panic
        std::fs::create_dir_all(Self::data_directory_path()).unwrap();
        // Open / create data file
        let data_file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(self.data_path());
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

    pub fn import_projects(&mut self) {
        let data_file = OpenOptions::new().read(true).open(self.data_path());

        if let Ok(data_file) = data_file {
            if let Ok(reader) = serde_json::from_reader(data_file) {
                self.projects = reader;
                self.projects.set_focus(true);
                self.update_tasks();
            }
        }
    }
}
