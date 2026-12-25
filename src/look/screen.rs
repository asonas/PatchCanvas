use super::{art, palette::*};

/// A picture of indexed dots, row by row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub w: i32,
    pub h: i32,
    pub dots: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Area {
    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < (self.x + self.w) as f64
            && y < (self.y + self.h) as f64
    }
}
impl Screen {
    pub fn new(w: i32, h: i32) -> Self {
        let mut s = Self::default();
        s.resize(w, h);
        s
    }
    /// Changes the size; the content is undefined afterwards, the memory is kept.
    pub fn resize(&mut self, w: i32, h: i32) {
        self.w = w.max(0);
        self.h = h.max(0);
        self.dots.resize(self.w as usize * self.h as usize, 0);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, colour: u8) {
        let a = x.clamp(0, self.w) as usize;
        let b = x.saturating_add(w).clamp(0, self.w) as usize;
        if a >= b {
            return;
        }
        for j in y.max(0)..y.saturating_add(h).min(self.h) {
            let row = j as usize * self.w as usize;
            self.dots[row + a..row + b].fill(colour);
        }
    }
    pub fn dot(&mut self, x: i32, y: i32, colour: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.dots[(y * self.w + x) as usize] = colour;
        }
    }
    pub fn stipple(&mut self, area: Area, colour: u8, odd: i32) {
        for j in area.y.max(0)..area.y.saturating_add(area.h).min(self.h) {
            for i in area.x.max(0)..area.x.saturating_add(area.w).min(self.w) {
                if (i + j).rem_euclid(2) == odd {
                    self.dot(i, j, colour);
                }
            }
        }
    }
    pub fn sprite(
        &mut self,
        sprite: &art::Sprite,
        x: i32,
        y: i32,
        main: u8,
        quiet: u8,
        accent: u8,
    ) {
        for j in 0..sprite.h {
            for i in 0..sprite.w {
                let c = match sprite.dots[(j * sprite.w + i) as usize] {
                    1 => main,
                    2 => quiet,
                    3 => accent,
                    _ => continue,
                };
                self.dot(x + i, y + j + sprite.y_offset, c);
            }
        }
    }
    pub fn icon(&mut self, name: &str, x: i32, y: i32, main: u8, quiet: u8) {
        self.sprite(art::icon(name), x, y, main, quiet, Ramp::Gate.shade(3));
    }
    pub fn centred(&mut self, name: &str, area: Area, main: u8, quiet: u8) {
        let s = art::icon(name);
        self.sprite(
            s,
            area.x + (area.w - s.w).div_euclid(2),
            area.y + (area.h - s.h).div_euclid(2),
            main,
            quiet,
            Ramp::Gate.shade(3),
        );
    }
    pub fn text(
        &mut self,
        text: &str,
        mut x: i32,
        y: i32,
        colour: u8,
        quiet_from: Option<usize>,
    ) -> i32 {
        for (at, sprite) in art::letters(text) {
            let c = if quiet_from.is_some_and(|q| at >= q) {
                ICON_OFF
            } else {
                colour
            };
            self.sprite(&sprite, x, y, c, QUIET, Ramp::Gate.shade(3));
            x += sprite.w + 1;
        }
        x
    }
}
