use super::*;
impl Painter<'_> {
    pub fn text_caret(&mut self, text: &str, at: usize, a: Area, offset: (i32, i32), all: bool) {
        let (dx, dy) = offset;
        self.screen.rect(
            a.x + dx + art::width(text) + 1,
            a.y + dy,
            1,
            a.h - 2 * dy,
            if all { Ramp::Gate.shade(4) } else { BRIGHT },
        );
        self.screen.rect(
            a.x + dx + art::width(&text[..at]) + 1,
            a.y + dy,
            1,
            a.h - 2 * dy,
            Ramp::Gate.shade(2),
        );
    }
    pub fn ants(&mut self, a: Area) {
        self.border(a, true, Ramp::Gate.shade(2));
    }
    fn border(&mut self, a: Area, animated: bool, colour: u8) {
        let Area { x: a, y: b, w, h } = a;
        for q in 0..2 * (w + h) {
            if (q + if animated {
                (self.time * 12.0) as i32
            } else {
                0
            })
            .rem_euclid(6)
                < 3
            {
                let (x, y) = if q < w {
                    (a + q, b)
                } else if q < w + h {
                    (a + w - 1, b + q - w)
                } else if q < 2 * w + h {
                    (a + 2 * w + h - q - 1, b + h - 1)
                } else {
                    (a, b + 2 * (w + h) - q - 1)
                };
                self.screen.dot(x, y, colour);
            }
        }
    }
    pub fn chosen(&mut self, bx: Place, buttons: Option<[Area; 2]>) {
        self.ants(bx.selection());
        if let Some([copy, bin]) = buttons {
            self.button("copy", copy, Press::Rest, ICON);
            self.button("bin", bin, Press::Rest, ICON);
        }
    }
    pub fn bubble(
        &mut self,
        text: &str,
        cx: i32,
        y: i32,
        caret: bool,
        below: bool,
        all: bool,
    ) -> Area {
        let width = art::width(text);
        let w = width + if caret { 12 } else { 9 };
        let x = cx - w.div_euclid(2);
        let h = art::line_height(text) + 2;
        self.screen.rect(x, y, w, h, INK);
        self.screen.rect(x + 1, y + 1, w - 2, h - 2, BRIGHT);
        let tip = if below { y - 1 } else { y + h };
        self.screen.rect(cx - 1, tip, 3, 1, INK);
        self.screen
            .rect(cx, if below { tip - 1 } else { tip + 1 }, 1, 1, INK);
        if all {
            self.screen
                .rect(x + 3, y + 2, width + 4, h - 4, Ramp::Gate.shade(4));
        }
        self.screen.text(text, x + 5, y + 3, BUBBLE, None);
        if caret {
            self.screen
                .rect(x + 5 + width + 1, y + 2, 1, h - 4, Ramp::Gate.shade(2));
        }
        area(x, y, w, h)
    }
    pub fn choices(&mut self, names: &[&str], at: usize, cx: i32, y: i32, colour: u8) -> Vec<Area> {
        let w = names.len() as i32 * 15 + 5;
        let x = cx - w.div_euclid(2);
        self.slab(area(x, y, w, 21), 2, PANEL_HI, BRIGHT, PANEL_LO);
        self.screen.rect(cx - 1, y - 1, 3, 1, INK);
        self.screen.rect(cx, y - 2, 1, 1, INK);
        names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let a = area(x + 3 + i as i32 * 15, y + 2, 14, 15);
                if i == at {
                    self.screen.rect(a.x, a.y, a.w, a.h, colour);
                }
                self.screen.centred(
                    name,
                    a,
                    if i == at { BRIGHT } else { ICON },
                    if i == at { BRIGHT } else { QUIET },
                );
                a
            })
            .collect()
    }
    pub fn slip(&mut self, icon: &str, lines: &[&str], colour: u8) -> Area {
        let w = 48 + lines.iter().map(|s| art::width(s)).max().unwrap_or(0);
        let h = lines.iter().map(|s| art::line_height(s)).sum::<i32>() + 9;
        let x = LEFT + 6;
        let y = self.screen.h - BOTTOM - h - 6;
        self.screen.stipple(area(x + 3, y + 3, w, h), INK, 0);
        self.slab(area(x, y, w, h), 2, PANEL_HI, BRIGHT, PANEL_LO);
        self.screen
            .centred(icon, area(x + 2, y + 1, 20, h - 3), colour, colour);
        let mut yy = y + 5;
        for s in lines {
            self.screen
                .text(s, x + 24, yy + i32::from(!s.is_ascii()), ICON, None);
            yy += art::line_height(s);
        }
        self.screen
            .centred("close", area(x + w - 19, y + 1, 18, h - 3), QUIET, QUIET);
        area(x, y, w, h)
    }
    pub fn empty(&mut self) {
        self.empty_below(TOP);
    }
    pub fn empty_below(&mut self, top: i32) {
        let cx = LEFT + (self.screen.w - LEFT).div_euclid(2);
        let cy = top + (self.screen.h - top - BOTTOM).div_euclid(2);
        let a = area(cx - 36, cy - 21, 72, 42);
        self.border(a, false, QUIET);
        self.screen.centred("hand", a, QUIET, QUIET);
    }
    pub fn ghost(&mut self, spec: &ModuleSpec, cx: f64, cy: f64) {
        let z = self.zoom;
        let b = Place::new(cx - TILE as f64 * z / 2.0, cy - TALL as f64 * z / 2.0, z);
        for y in b.top.max(0)..b.b.min(self.screen.h) {
            for x in b.x.max(0)..b.r.min(self.screen.w) {
                let edge = x == b.x || x == b.r - 1 || y == b.top || y == b.b - 1;
                if (edge && (x + y).rem_euclid(4) < 2) || (!edge && (x + y).rem_euclid(2) == 0) {
                    self.screen.dot(x, y, if edge { QUIET } else { SHADOW });
                }
            }
        }
        solids::solid(spec, &chrome::design_values(spec), &State::default()).draw(
            self.screen,
            (b.x + b.r) as f64 / 2.0,
            b.top as f64 + 0.6 * (b.front - b.top) as f64 - 6.0 * z,
            20.5 * z,
            -0.5,
            0.46,
        );
    }
    pub fn sheet(&mut self, standalone: bool) -> Area {
        let mut rows = [
            vec![
                vec!["mouse_left", "hand"],
                vec!["shift", "mouse_left", "marquee"],
                vec!["command", "mouse_wheel", "magnifier"],
                vec!["F", "fit"],
                vec!["L", "arrange"],
                vec!["command", "0", "one_to_one"],
                vec!["mouse_double", "digits"],
                vec!["space", "play"],
            ],
            vec![
                vec!["command", "Z", "undo"],
                vec!["shift", "command", "Z", "redo"],
                vec!["command", "D", "copy"],
                vec!["delete", "bin"],
                vec!["command", "S", "save"],
                vec!["shift", "command", "S", "save_as"],
                vec!["command", "O", "open"],
                vec!["P", "drawer"],
            ],
        ];
        if !standalone {
            for col in &mut rows {
                col.retain(|r| {
                    !matches!(
                        r.last(),
                        Some(
                            &"play"
                                | &"fit"
                                | &"arrange"
                                | &"save"
                                | &"save_as"
                                | &"open"
                                | &"drawer"
                        )
                    )
                });
            }
        }
        let w = 262;
        let h = 13 + 23 * rows.iter().map(|c| c.len()).max().unwrap_or(0) as i32;
        let x0 = LEFT + (self.screen.w - LEFT - w).div_euclid(2);
        let y0 = TOP + (self.screen.h - TOP - BOTTOM - h).div_euclid(2);
        self.screen.stipple(area(x0 + 5, y0 + 5, w, h), INK, 0);
        self.slab(area(x0, y0, w, h), 3, PANEL, PANEL_HI, PANEL_LO);
        for (c, col) in rows.iter().enumerate() {
            for (r, row) in col.iter().enumerate() {
                let y = y0 + 9 + r as i32 * 23;
                let right = x0 + 72 + c as i32 * 130;
                let mut x = right;
                for part in row[..row.len() - 1].iter().rev() {
                    if part.starts_with("mouse") {
                        x -= 14;
                        self.screen.icon(part, x + 1, y + 1, ICON, QUIET);
                    } else {
                        x -= 18;
                        self.slab(area(x, y, 16, 16), 3, PANEL_HI, BRIGHT, PANEL_LO);
                        if art::has_icon(part) {
                            self.screen.centred(part, area(x, y, 16, 13), ICON, QUIET);
                        } else {
                            self.screen.text(part, x + 6, y + 3, ICON, None);
                        }
                    }
                }
                self.screen.icon("to", right + 4, y + 5, QUIET, QUIET);
                self.screen.centred(
                    row.last().unwrap(),
                    area(right + 18, y, 18, 16),
                    ICON,
                    QUIET,
                );
            }
        }
        area(x0, y0, w, h)
    }
}
