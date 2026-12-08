use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use crossterm::style::Stylize;
use terminal::{Buffer, Rect, border};

use crate::widgets::PopupWidget;
use crate::widgets::Widget;

pub struct LineInput {
    input: String,
    visible: bool,
    prompt: &'static str,
}

impl LineInput {
    pub fn new() -> Self {
        LineInput {
            input: String::new(),
            visible: false,
            prompt: "Insert value here",
        }
    }

    pub fn value(&self) -> String {
        self.input.to_owned()
    }

    pub fn set_value(&mut self, input: String) {
        self.input = input;
    }
    pub fn set_prompt(&mut self, prompt: &'static str) {
        self.prompt = prompt;
    }
}

impl Widget for LineInput {
    fn render(&self, buffer: &mut Buffer, available_area: &Rect) {
        let mut area = self.rect(available_area);
        border(buffer, &mut area, true, self.prompt.to_owned(), None, None);
        // TODO: Make this more user friendly by adding a blinking cursor
        // https://docs.rs/crossterm/latest/crossterm/cursor/enum.SetCursorStyle.html#variant.BlinkingBar
        let mut start = self.input.len().saturating_sub(usize::from(area.width));
        // splitting a UTF-8 char at random can break it, so we advance until we arrive at the
        // next boundary
        while !self.input.is_char_boundary(start) {
            start += 1;
        }
        buffer.write_string(
            &area,
            area.x,
            area.y,
            self.input[start..].to_string().reset(),
        );
    }

    fn rect(&self, available_rect: &Rect) -> Rect {
        let width = available_rect.width.min(120);
        Rect {
            x: available_rect.x + (available_rect.width / 4).min(available_rect.width - width),
            y: available_rect.y + available_rect.height / 4,
            width,
            height: 3,
        }
    }
}

impl PopupWidget for LineInput {
    fn process_input(&mut self, key_event: &KeyEvent) {
        // visible was introduced to be able to differentiate between the
        // line_input being displayed and user input after displaying the line_input
        if self.visible {
            match key_event.code {
                KeyCode::Char(char) => self.input.push(char),
                KeyCode::Backspace => drop(self.input.pop()),
                KeyCode::Esc => {
                    self.visible = false;
                    self.input.clear();
                }
                _ => {}
            }
            // key codes but with modifiers
            if let KeyEvent {
                code: KeyCode::Char('w'),
                modifiers: KeyModifiers::CONTROL,
                ..
            } = key_event
            {
                self.input.clear();
            }
        } else {
            self.visible = true;
        }
    }

    fn close(&mut self) {
        self.visible = false;
        self.input.clear();
    }
}
