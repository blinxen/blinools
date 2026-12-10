use crossterm::style::Stylize;
use terminal::{Buffer, Rect, border};

pub fn render(buffer: &mut Buffer, area: &Rect, tasks_focused: bool) {
    let mut popup = Rect {
        x: area.x,
        y: area.y + 1,
        width: area.width,
        height: 5,
    };
    let (title, actions) = if tasks_focused {
        (
            "Tasks help",
            "i Add task   r Rename task   e Edit   d Toggle done   Delete Delete task",
        )
    } else {
        (
            "Projects help",
            "i Add project task   r Rename project   Delete Delete project tasks",
        )
    };
    border(buffer, &mut popup, true, title.to_owned(), None, None);
    let lines = [
        "↑/↓ Move   Enter Focus tasks",
        actions,
        "R Refresh   Esc or ? Close help",
    ];
    for (row, line) in lines.into_iter().enumerate() {
        buffer.write_string(
            &popup,
            popup.x,
            popup.y + row as u16,
            line.to_owned().stylize(),
        );
    }
}
