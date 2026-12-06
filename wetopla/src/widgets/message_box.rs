use crossterm::event::{KeyCode, KeyEvent};
use crossterm::style::{StyledContent, Stylize};

use crate::buffer::Buffer;
use crate::utils::border;
use crate::widgets::PopupWidget;
use crate::widgets::Rect;
use crate::widgets::Widget;

#[derive(PartialEq)]
enum Button {
    Ok,
    No,
}

pub struct MessageBox {
    question: String,
    visible: bool,
    selected: Button,
}

impl MessageBox {
    pub fn new() -> Self {
        MessageBox {
            question: String::new(),
            visible: false,
            selected: Button::No,
        }
    }

    pub fn accepted(&self) -> bool {
        self.selected == Button::Ok
    }

    pub fn set_question(&mut self, text: &str) {
        self.question = text.to_owned();
    }

    fn style_button(label: String, selected: bool) -> StyledContent<String> {
        if selected {
            label.black().on_white().bold()
        } else {
            label.stylize()
        }
    }
}

impl Widget for MessageBox {
    fn render(&self, buffer: &mut Buffer, available_area: &Rect) {
        let mut area = self.rect(available_area);
        // Draw border
        border(buffer, &mut area, true, String::new(), None, None);
        // Draw message box
        let question_width = self.question.chars().count() as u16;
        let question_x = area.x + area.width.saturating_sub(question_width) / 2;
        buffer.write_string(
            &area,
            question_x,
            area.y + area.height / 3,
            self.question.clone().yellow(),
        );
        let button_y = area.y + area.height.saturating_sub(1);
        let button_margin = 9;
        buffer.write_string(
            &area,
            area.x + button_margin,
            button_y,
            Self::style_button(String::from("Yes"), self.selected == Button::Ok),
        );
        buffer.write_string(
            &area,
            area.x + area.width.saturating_sub(button_margin),
            button_y,
            Self::style_button(String::from("No"), self.selected == Button::No),
        );
    }

    fn rect(&self, available_rect: &Rect) -> Rect {
        // Keep the preferred offset when the box fits there.
        let width = available_rect.width.min(100);
        let height = available_rect.height.min(7);
        Rect {
            x: available_rect.x + (available_rect.width / 4).min(available_rect.width - width),
            y: available_rect.y + (available_rect.height / 4).min(available_rect.height - height),
            width,
            height,
        }
    }
}

impl PopupWidget for MessageBox {
    fn process_input(&mut self, key_event: &KeyEvent) {
        // visible was introduced to be able to differentiate between the
        // line_input being displayed and user input after displaying the line_input
        if self.visible {
            if key_event.code == KeyCode::Tab {
                self.selected = if self.selected == Button::Ok {
                    Button::No
                } else {
                    Button::Ok
                };
            }
        } else {
            self.visible = true;
        }
    }

    fn close(&mut self) {
        self.visible = false;
        self.selected = Button::No;
        self.question = String::new();
    }
}
