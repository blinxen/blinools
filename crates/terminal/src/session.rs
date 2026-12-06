use std::io::{self, stdout};

use crate::Rect;
use crossterm::{
    cursor::{Hide, Show},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};

pub struct Session {
    active: bool,
}

impl Session {
    pub fn enter() -> io::Result<Self> {
        let mut session = Self { active: false };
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

    pub fn suspend(&mut self) -> io::Result<()> {
        if !self.active {
            return Ok(());
        }

        let raw_mode = disable_raw_mode();
        let screen = execute!(stdout(), LeaveAlternateScreen, DisableMouseCapture);
        let cursor = execute!(stdout(), Show);
        raw_mode.and(screen).and(cursor)?;
        self.active = false;
        Ok(())
    }

    pub fn resume(&mut self) -> io::Result<()> {
        if self.active {
            return Ok(());
        }

        enable_raw_mode()?;
        self.active = true;

        let result = execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, Hide);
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
