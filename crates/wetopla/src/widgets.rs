pub mod help;
pub mod line_input;
pub mod message_box;

use crossterm::event::KeyEvent;
use terminal::{Buffer, Rect};

pub trait Widget {
    // Render the widget
    // `available_area` is the whole area that the widget can occupy
    fn render(&self, buffer: &mut Buffer, available_area: &Rect);
    // Calculate the area that the widget will occupy
    fn rect(&self, available_area: &Rect) -> Rect;
}

// A PopupWidget is basically a message box, similar to QMessageBox from QT
pub trait PopupWidget {
    // Process a key event
    fn process_input(&mut self, key_event: &KeyEvent);
    // Close the widget and save the user input
    fn close(&mut self);
}
