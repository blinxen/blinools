use std::io::{self, stdout};

use crate::Rect;
use crossterm::{
    cursor::{Hide, MoveTo, SetCursorStyle, Show},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};

pub struct Session {
    active: bool,
    cursor_style: Option<SetCursorStyle>,
}

impl Session {
    pub fn enter() -> io::Result<Self> {
        let mut session = Self {
            active: false,
            cursor_style: None,
        };
        session.resume()?;
        Ok(session)
    }

    pub fn size(&self) -> io::Result<Rect> {
        let (width, height) = crossterm::terminal::size()?;
        Ok(Rect {
            x: 0,
            y: 0,
            width,
            height,
        })
    }

    pub fn hide_cursor(&self) -> io::Result<()> {
        execute!(stdout(), Hide)
    }

    pub fn show_cursor_at(&self, x: u16, y: u16) -> io::Result<()> {
        execute!(stdout(), MoveTo(x, y), Show)
    }

    pub fn cursor_style(&mut self, style: SetCursorStyle) -> io::Result<()> {
        self.cursor_style = Some(style);
        if self.active {
            execute!(stdout(), style)?;
        }
        Ok(())
    }

    pub fn suspend(&mut self) -> io::Result<()> {
        if !self.active {
            return Ok(());
        }

        let raw_mode = disable_raw_mode();
        let screen = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture);
        let style = if self.cursor_style.is_some() {
            execute!(stdout(), SetCursorStyle::DefaultUserShape)
        } else {
            Ok(())
        };
        let cursor = execute!(stdout(), Show);
        raw_mode.and(screen).and(style).and(cursor)?;
        self.active = false;
        Ok(())
    }

    pub fn resume(&mut self) -> io::Result<()> {
        if self.active {
            return Ok(());
        }

        enable_raw_mode()?;
        self.active = true;

        let result =
            execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, Hide).and_then(|()| {
                if let Some(style) = self.cursor_style {
                    execute!(stdout(), style)?;
                }
                Ok(())
            });
        if result.is_err() {
            let _ = self.suspend();
        }
        result
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.suspend();
    }
}
