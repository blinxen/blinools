use crate::utils::Rect;
use crossterm::{
    QueueableCommand,
    cursor::MoveTo,
    style::{ContentStyle, PrintStyledContent, StyledContent},
    terminal::{Clear, ClearType},
};
use std::io::{Stdout, Write, stdout};

pub struct Buffer {
    current: Vec<Vec<StyledContent<char>>>,
    previous: Vec<Vec<StyledContent<char>>>,
    stdout: Stdout,
    area: Rect,
    clear_before_flush: bool,
}

impl Buffer {
    // Create a buffer that has only empty cells
    pub fn new(area: Rect) -> Self {
        Buffer {
            current: Buffer::init_buffer(area.height, area.width),
            previous: Buffer::init_buffer(area.height, area.width),
            stdout: stdout(),
            area,
            clear_before_flush: false,
        }
    }

    pub fn resize(&mut self, area: &Rect) {
        if self.area == *area {
            return;
        }
        self.area = area.clone();
        self.reset();
    }

    fn init_buffer(rows: u16, columns: u16) -> Vec<Vec<StyledContent<char>>> {
        vec![
            vec![StyledContent::new(ContentStyle::default(), ' '); columns as usize];
            rows as usize
        ]
    }

    pub fn write_string(
        &mut self,
        local_area: &Rect,
        x: u16,
        y: u16,
        content: StyledContent<String>,
    ) {
        let global_area = &self.area;
        // for now skip writes that would be outside the local / global boundry
        for area in [local_area, global_area] {
            if x < area.x || y < area.y || x - area.x >= area.width || y - area.y >= area.height {
                return;
            }
        }

        let local_width = local_area.width - (x - local_area.x);
        let global_width = global_area.width - (x - global_area.x);
        let width = usize::from(local_width.min(global_width));
        let row = &mut self.current[usize::from(y - global_area.y)];
        let start = usize::from(x - global_area.x);
        let cells = &mut row[start..start + width];
        for (cell, character) in cells.iter_mut().zip(content.content().chars()) {
            *cell = StyledContent::new(*content.style(), character);
        }
    }

    pub fn flush(&mut self) -> std::io::Result<()> {
        if self.clear_before_flush {
            self.stdout.queue(Clear(ClearType::All))?;
            self.previous = Buffer::init_buffer(self.area.height, self.area.width);
        }

        'outer: for (row, rows) in self.current.iter().enumerate() {
            for (column, cell) in rows.iter().enumerate() {
                if &self.previous[row][column] != cell {
                    let abs_column = column as u16 + self.area.x;
                    let abs_row = row as u16 + self.area.y;

                    // Don't show lines that don't fit vertically
                    if (self.area.y + self.area.height) < abs_row {
                        continue 'outer;
                    }

                    self.stdout.queue(MoveTo(abs_column, abs_row))?;

                    // Truncate lines that don't fit horizontally
                    if (self.area.x + self.area.width) < abs_column {
                        self.stdout.queue(MoveTo(abs_column - 4, abs_row))?;
                        self.stdout.queue(PrintStyledContent(StyledContent::new(
                            *cell.style(),
                            "<<<<",
                        )))?;
                        continue 'outer;
                    }

                    self.stdout.queue(PrintStyledContent(*cell))?;
                    self.previous[row][column] = *cell;
                }
            }
        }

        self.stdout.flush()?;
        self.clear_before_flush = false;
        self.current = Buffer::init_buffer(self.area.height, self.area.width);

        Ok(())
    }

    pub fn reset(&mut self) {
        self.clear_before_flush = true;
        self.current = Buffer::init_buffer(self.area.height, self.area.width);
    }
}
