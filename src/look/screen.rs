/// A picture of indexed dots, row by row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub w: i32,
    pub h: i32,
    pub dots: Vec<u8>,
}
impl Screen {
    pub fn new(w: i32, h: i32) -> Self {
        let mut screen = Self::default();
        screen.resize(w, h);
        screen
    }
    /// Changes the size; content is undefined afterwards, memory is kept.
    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w.max(0);
        self.h = h.max(0);
        self.dots.resize(self.w as usize * self.h as usize, 0);
    }
}
