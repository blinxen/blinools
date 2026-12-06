#[derive(Clone, PartialEq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub height: u16,
    pub width: u16,
}

impl Rect {
    pub fn resize(&self, width: u16, height: u16) -> Self {
        let x_offset = (i32::from(self.width) - i32::from(width)) / 2;
        let y_offset = (i32::from(self.height) - i32::from(height)) / 2;

        Self {
            x: self.x.saturating_add_signed(x_offset as i16),
            y: self.y.saturating_add_signed(y_offset as i16),
            width,
            height,
        }
    }

    pub fn split_by_height(&self) -> (Self, Self) {
        let height = self.height / 2;
        let mut one = self.clone();
        let mut two = self.clone();

        one.height = height + 1;
        two.y += one.height;
        two.height = self.height - one.height;

        (one, two)
    }
}
