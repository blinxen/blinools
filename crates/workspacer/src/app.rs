use crate::workspaces::{self, Workspace};
use blinools_config::workspacer::Config;
use crossterm::event::{KeyCode, KeyModifiers};
use crossterm::style::{ContentStyle, StyledContent, Stylize};
use nucleo::Nucleo;
use nucleo::pattern::{CaseMatching, Normalization};
use std::io::Error as IOError;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use terminal::{Buffer, Session, border, build_line};

fn init_matcher(workspace_list: &Path) -> Nucleo<Workspace> {
    let workspaces = workspaces::read_workspaces(workspace_list);
    let matcher = Nucleo::new(
        nucleo::Config::DEFAULT,
        Arc::new(|| {}),
        None,
        // Name + path
        2,
    );
    let injector = matcher.injector();
    // TODO: Remove clones
    for workspace in workspaces.clone() {
        injector.push(workspace, |workspace, cols| {
            cols[0] = workspace.title.clone().into();
            cols[1] = workspace.path.clone().into();
        });
    }

    matcher
}

pub struct App<'a> {
    session: &'a mut Session,
    config: Config,
    workspace_list: PathBuf,
    selected_workspace: usize,
    error_line: String,
    error_line_reset_time: Duration,
    buffer: Buffer,
    search_query: String,
    matcher: Nucleo<Workspace>,
    pub quit: bool,
}

impl<'a> App<'a> {
    pub fn new(config: Config, workspace_list: PathBuf, session: &'a mut Session) -> Self {
        let size = session.size().expect("Could not determine terminal size");
        App {
            matcher: init_matcher(&workspace_list),
            config,
            workspace_list,
            selected_workspace: 0,
            error_line: String::new(),
            error_line_reset_time: Duration::new(0, 0),
            buffer: Buffer::new(size.resize(size.width / 2, size.height / 2)),
            session,
            quit: false,
            search_query: String::new(),
        }
    }

    fn log_error(&mut self, error: &str) {
        self.error_line_reset_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::new(0, 0))
            + Duration::from_secs(5);
        self.error_line.push_str(error);
    }

    pub fn render(&mut self) -> Result<(), IOError> {
        let mut top_line_offset = 0;
        let size = self
            .session
            .size()
            .expect("Could not determine terminal size");
        let area = size.resize(size.width / 2, size.height / 2);
        self.matcher.tick(10);
        self.buffer.resize(&area);

        // Draw border
        let mut content_area = area.clone();
        border(
            &mut self.buffer,
            &mut content_area,
            true,
            String::from("WORKSPACER"),
            None,
            Some(self.error_line.clone().red()),
        );
        top_line_offset += 1;

        // Draw search line
        let search_line_y = area.y + top_line_offset;
        let search_start = self
            .search_query
            .char_indices()
            .rev()
            .nth(usize::from(content_area.width))
            .map_or(0, |(index, character)| index + character.len_utf8());
        let visible_search = &self.search_query[search_start..];
        let cursor_offset =
            (visible_search.chars().count() as u16).min(content_area.width.saturating_sub(1));
        self.buffer.write_string(
            &content_area,
            content_area.x,
            search_line_y,
            StyledContent::new(ContentStyle::default(), visible_search.to_string()),
        );
        top_line_offset += 1;
        self.buffer.write_string(
            &content_area,
            content_area.x,
            area.y + top_line_offset,
            StyledContent::new(
                ContentStyle::default().dark_grey(),
                build_line("─", usize::from(content_area.width), "─"),
            ),
        );

        // Draw workspaces
        for (index, workspace) in
            self.workspaces_to_render((area.height - top_line_offset - 3) as usize)
        {
            top_line_offset += 1;
            let style = if index == self.selected_workspace {
                ContentStyle::default().black().on_white()
            } else {
                ContentStyle::default().reset()
            };
            self.buffer.write_string(
                &content_area,
                content_area.x,
                area.y + top_line_offset,
                StyledContent::new(
                    style,
                    build_line(
                        &format!("{} <{}>", workspace.title, workspace.path),
                        usize::from(content_area.width),
                        " ",
                    ),
                ),
            );
        }

        let key_bindings = [
            "[CTRL + q] Quit",
            "[<ENTER>] Enter workspace",
            "[CTRL + e] Edit workspaces",
            "[CTRL + w] Clear search",
        ];
        let mut start = area.x + 1;
        for (index, key) in key_bindings.iter().enumerate() {
            self.buffer.write_string(
                &area,
                start,
                area.y + area.height - 1,
                StyledContent::new(ContentStyle::default().white(), String::from(*key)),
            );
            start += key.len() as u16 + index as u16 + 2;
        }

        self.session.hide_cursor()?;
        self.buffer.flush()?;
        self.session
            .show_cursor_at(content_area.x + cursor_offset, search_line_y)
    }

    pub fn handle_key_event(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
    ) -> Result<(), IOError> {
        if modifiers == KeyModifiers::CONTROL {
            match code {
                KeyCode::Char('q') => self.quit = true,
                KeyCode::Char('w') => {
                    self.search_query.clear();
                    self.parse_search_query(false);
                }
                KeyCode::Char('e') => {
                    self.buffer.reset();
                    self.session.suspend()?;
                    if Command::new(&self.config.edit_command)
                        .arg(&self.workspace_list)
                        .status()
                        .is_ok()
                    {
                        self.matcher = init_matcher(&self.workspace_list);
                    } else {
                        self.log_error("Could not open / save workspaces file");
                    }
                    self.selected_workspace = 0;
                    self.session.resume()?;
                }
                _ => {}
            }
        } else {
            match code {
                KeyCode::Enter => {
                    let workspace = self
                        .matcher
                        .snapshot()
                        .get_matched_item(self.selected_workspace as u32);
                    if let Some(workspace) = workspace {
                        self.buffer.reset();
                        self.session.suspend()?;
                        if let Err(error) = workspaces::exec_workspace(&self.config, workspace.data)
                        {
                            self.log_error(&error.to_string());
                        };
                        self.session.resume()?;
                    }
                }
                KeyCode::Up => {
                    if self.matcher.snapshot().matched_item_count() > 1 {
                        self.selected_workspace = if self.selected_workspace == 0 {
                            self.matcher.snapshot().matched_item_count() as usize - 1
                        } else {
                            self.selected_workspace - 1
                        };
                    }
                }
                KeyCode::Down => {
                    if self.matcher.snapshot().matched_item_count() > 1 {
                        self.selected_workspace = if self.selected_workspace
                            == (self.matcher.snapshot().matched_item_count() as usize - 1)
                        {
                            0
                        } else {
                            self.selected_workspace + 1
                        };
                    }
                }
                KeyCode::Backspace => {
                    self.search_query.pop();
                    self.parse_search_query(false);
                }
                KeyCode::Char(c) => {
                    self.search_query.push(c);
                    self.parse_search_query(true);
                }
                _ => {}
            }
        }

        if self.error_line_reset_time
            < SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("ERROR REAEDING SYSTEM TIME")
        {
            self.error_line.clear();
        }

        Ok(())
    }

    fn workspaces_to_render(&self, max_length: usize) -> Vec<(usize, Workspace)> {
        // To make the list scrollable we need to calculate the starting index
        // The starting index is the index of the first element that we want to show in the list
        let starting_index = if self.selected_workspace >= (max_length) {
            self.selected_workspace.saturating_sub(max_length) + 1
        } else {
            self.selected_workspace.saturating_sub(max_length)
        };

        self.matcher
            .snapshot()
            .matched_items(..)
            // TODO: I don't like the clone here
            .map(|w| w.data.clone())
            .enumerate()
            .filter(|&(i, _)| i >= starting_index)
            .take(max_length)
            .collect()
    }

    fn parse_search_query(&mut self, append: bool) {
        self.selected_workspace = 0;
        self.matcher.pattern.reparse(
            0,
            &self.search_query,
            CaseMatching::Ignore,
            Normalization::Smart,
            append,
        );
        self.matcher.pattern.reparse(
            1,
            &self.search_query,
            CaseMatching::Ignore,
            Normalization::Smart,
            append,
        );
    }
}
