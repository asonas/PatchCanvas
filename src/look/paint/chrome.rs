use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderKey {
    New,
    Drawer,
    Open,
    Save,
    Reload,
    Keep,
    Undo,
    Redo,
    Fit,
    Arrange,
    Play,
    Volume,
    Theme,
    Help,
}
impl HeaderKey {
    pub(crate) fn name(self, night: bool, discard: bool) -> &'static str {
        match self {
            Self::New => {
                if discard {
                    "bin"
                } else {
                    "new"
                }
            }
            Self::Open => {
                if discard {
                    "bin"
                } else {
                    "open"
                }
            }
            Self::Save => "save",
            Self::Drawer => "drawer",
            Self::Reload => "reload",
            Self::Keep => "keep",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Fit => "fit",
            Self::Arrange => "arrange",
            Self::Play => "play",
            Self::Volume => "speaker",
            Self::Theme => {
                if night {
                    "moon"
                } else {
                    "sun"
                }
            }
            Self::Help => "help",
        }
    }
}
pub struct Header<'a> {
    pub name: &'a str,
    pub level: [f64; 2],
    pub peaks: Option<[f64; 2]>,
    pub dirty: bool,
    pub drawer: bool,
    pub disk: bool,
    pub fresh: bool,
    pub run: bool,
    pub discard: Option<HeaderKey>,
    pub undo: bool,
    pub redo: bool,
    pub hot: Option<HeaderKey>,
    pub night: bool,
    pub volume: f64,
    pub load: f64,
}
impl Default for Header<'_> {
    fn default() -> Self {
        Self {
            name: "",
            level: [0.6, 0.56],
            peaks: None,
            dirty: false,
            drawer: false,
            disk: false,
            fresh: false,
            run: true,
            discard: None,
            undo: true,
            redo: false,
            hot: None,
            night: false,
            volume: 54.0 / 66.0,
            load: 0.07,
        }
    }
}
pub struct Footer<'a> {
    pub macros: [f64; 8],
    pub icon: Option<&'a str>,
    pub name: &'a str,
    pub value: &'a str,
    pub typed: Option<bool>,
}
impl Default for Footer<'_> {
    fn default() -> Self {
        Self {
            macros: [0.0; 8],
            icon: None,
            name: "",
            value: "",
            typed: None,
        }
    }
}
impl Footer<'_> {
    pub fn areas(w: i32, h: i32) -> ([Area; 8], Area) {
        let y = h - BOTTOM;
        let knobs = std::array::from_fn(|i| area(LEFT + 3 + i as i32 * 31, y + 4, 30, BOTTOM - 6));
        let x = LEFT + 3 + 8 * 31 + 7;
        (knobs, area(x + 17, y + 8, w - x - 22, 17))
    }
}
impl Painter<'_> {
    pub fn slab(&mut self, a: Area, lip: i32, face: u8, hi: u8, lo: u8) {
        let Area { x, y, w, h } = a;
        self.screen.rect(x, y, w, h, INK);
        self.screen.rect(x + 1, y + 1, w - 2, h - 2 - lip, face);
        self.screen.rect(x + 1, y + 1, w - 2, 1, hi);
        self.screen.rect(x + 1, y + 1, 1, h - 2 - lip, hi);
        self.screen.rect(x + 1, y + h - 1 - lip, w - 2, lip, lo);
    }
    pub fn button(&mut self, name: &str, a: Area, press: Press, colour: u8) {
        let Area { x, y, w, h } = a;
        match press {
            Press::Hot => {
                self.slab(area(x, y - 1, w, h + 1), 3, PANEL_HI, BRIGHT, PANEL_LO);
                self.screen
                    .centred(name, area(x, y - 1, w, h - 2), colour, QUIET);
            }
            Press::Off => self
                .screen
                .centred(name, area(x, y, w, h - 2), ICON_OFF, ICON_OFF),
            Press::Down => {
                self.screen.rect(x, y + 1, w, h - 1, INK);
                self.screen.rect(x + 1, y + 2, w - 2, h - 3, PANEL_LO);
                self.screen
                    .centred(name, area(x, y + 1, w, h - 1), colour, QUIET);
            }
            Press::Rest => {
                self.slab(a, 2, PANEL_HI, BRIGHT, PANEL_LO);
                self.screen
                    .centred(name, area(x, y, w, h - 2), colour, QUIET);
            }
        }
    }
    pub fn header(&mut self, head: &Header<'_>) -> Vec<(HeaderKey, Area)> {
        let w = self.screen.w;
        let tight = w < 600;
        let mut areas = Vec::new();
        self.screen.rect(0, 0, w, TOP, PANEL);
        self.screen.rect(0, 0, w, 1, PANEL_HI);
        self.screen.rect(0, TOP - 3, w, 2, PANEL_LO);
        self.screen.rect(0, TOP - 1, w, 1, INK);
        let key = |p: &mut Self,
                   k: HeaderKey,
                   a: Area,
                   on: bool,
                   down: bool,
                   c: u8,
                   areas: &mut Vec<_>| {
            p.button(
                k.name(head.night, head.discard == Some(k)),
                a,
                if !on {
                    Press::Off
                } else if down {
                    Press::Down
                } else if head.hot == Some(k) {
                    Press::Hot
                } else {
                    Press::Rest
                },
                c,
            );
            if on {
                areas.push((k, a));
            }
        };
        let mut x = 4;
        for k in [HeaderKey::New, HeaderKey::Open, HeaderKey::Save] {
            key(
                self,
                k,
                area(x, 2, 19, 18),
                true,
                false,
                if head.discard == Some(k) {
                    Ramp::Gate.shade(2)
                } else {
                    ICON
                },
                &mut areas,
            );
            x += 21;
        }
        if head.dirty {
            self.screen.rect(x - 7, 3, 4, 4, INK);
            self.screen.rect(x - 6, 4, 2, 2, Ramp::Gate.shade(3));
        }
        x += 6;
        key(
            self,
            HeaderKey::Drawer,
            area(x, 2, 19, 18),
            true,
            head.drawer,
            ICON,
            &mut areas,
        );
        x += 25;
        let cells = if tight { 10 } else { 20 };
        let block = 42
            + if tight { 27 } else { 48 }
            + 8
            + 24
            + 6
            + 17
            + 56
            + 8
            + cells * 4
            + 6
            + if tight { 0 } else { 24 }
            + 44;
        let room = w
            - block
            - x
            - 6
            - if head.disk {
                62
            } else if head.fresh {
                16
            } else {
                0
            };
        let end = self.screen.text(
            &art::fitted(&format!("{}.patch", head.name), room),
            x,
            7,
            ICON,
            Some(head.name.chars().count()),
        );
        if head.disk {
            x = end + 5;
            self.screen.icon(
                "torn",
                x,
                5,
                Ramp::Gate.shade(if (self.time * 3.0) as i32 % 2 == 0 {
                    2
                } else {
                    4
                }),
                QUIET,
            );
            key(
                self,
                HeaderKey::Reload,
                area(x + 16, 2, 19, 18),
                true,
                false,
                ICON,
                &mut areas,
            );
            key(
                self,
                HeaderKey::Keep,
                area(x + 37, 2, 19, 18),
                true,
                false,
                ICON,
                &mut areas,
            );
        }
        if head.fresh && !head.disk {
            self.screen.icon("reload", end + 5, 5, ICON, QUIET);
        }
        x = w - block;
        key(
            self,
            HeaderKey::Undo,
            area(x, 2, 19, 18),
            head.undo,
            false,
            ICON,
            &mut areas,
        );
        key(
            self,
            HeaderKey::Redo,
            area(x + 21, 2, 19, 18),
            head.redo,
            false,
            ICON,
            &mut areas,
        );
        x += 42;
        key(
            self,
            HeaderKey::Fit,
            area(x + 6, 2, 19, 18),
            true,
            false,
            ICON,
            &mut areas,
        );
        if !tight {
            key(
                self,
                HeaderKey::Arrange,
                area(x + 27, 2, 19, 18),
                true,
                false,
                ICON,
                &mut areas,
            );
        }
        x += if tight { 27 } else { 48 };
        x += 8;
        key(
            self,
            HeaderKey::Play,
            area(x, 1, 24, 19),
            true,
            head.run,
            if head.run { Ramp::Gate.shade(2) } else { ICON },
            &mut areas,
        );
        x += 30;
        self.screen.icon("speaker", x, 5, ICON, QUIET);
        x += 17;
        areas.push((HeaderKey::Volume, area(x, 2, 56, 17)));
        for i in 0..14 {
            let h = 3 + i;
            self.screen.rect(
                x + i * 4,
                18 - h,
                3,
                h,
                if i < (head.volume * 14.0).round_ties_even() as i32 {
                    ICON
                } else {
                    PANEL_LO
                },
            );
        }
        x += 56 + 8;
        for (c, &v) in head.level.iter().enumerate() {
            for i in 0..cells {
                let on = head.run && (i as f64) / (cells as f64) < v;
                let col = if i as f64 >= cells as f64 * 0.9 {
                    Ramp::Output.shade(2)
                } else if i as f64 >= cells as f64 * 0.7 {
                    Ramp::Source.shade(2)
                } else {
                    Ramp::Control.shade(2)
                };
                self.screen.rect(
                    x + i * 4,
                    4 + c as i32 * 8,
                    3,
                    6,
                    if on { col } else { PANEL_LO },
                );
            }
            if let Some(peaks) = head.peaks
                && peaks[c] > 0.0
            {
                let at = (peaks[c] * (cells * 4) as f64).min((cells * 4 - 1) as f64) as i32;
                self.screen.rect(x + at, 4 + c as i32 * 8, 1, 6, ICON);
            }
        }
        x += cells * 4 + 6;
        if !tight {
            self.screen.icon("chip", x, 5, ICON, QUIET);
            for i in 0..5 {
                self.screen.rect(
                    x + 13,
                    15 - i * 3,
                    5,
                    2,
                    if i < (head.load * 5.0).ceil() as i32 {
                        ICON
                    } else {
                        PANEL_LO
                    },
                );
            }
        }
        key(
            self,
            HeaderKey::Theme,
            area(w - 44, 2, 19, 18),
            true,
            false,
            ICON,
            &mut areas,
        );
        key(
            self,
            HeaderKey::Help,
            area(w - 23, 2, 19, 18),
            true,
            false,
            ICON,
            &mut areas,
        );
        areas
    }
    pub fn shelf(&mut self, hot: Option<&str>) -> Vec<(&'static str, Area)> {
        self.screen.rect(0, TOP, LEFT, self.screen.h - TOP, PANEL);
        self.screen
            .rect(LEFT - 3, TOP, 2, self.screen.h - TOP, PANEL_LO);
        self.screen.rect(LEFT - 1, TOP, 1, self.screen.h - TOP, INK);
        let pitch = 40.min((self.screen.h - TOP - 2).div_euclid(8));
        let base = if pitch < 34 { 5 } else { 9 };
        let mut areas = Vec::new();
        for (i, spec) in CATALOGUE.iter().enumerate() {
            let x = 2 + (i as i32 % 2) * 28;
            let y = TOP + 1 + (i as i32 / 2) * pitch;
            let b = y + pitch - 2;
            let f = palette::group(spec.group);
            let stage = palette::stage(spec.group);
            self.screen.rect(x, b - base - 5, 26, base + 5, INK);
            self.screen.rect(x + 1, b - base - 4, 24, 4, stage);
            self.screen.rect(x + 1, b - base, 24, base - 1, f.shade(2));
            let up = if hot == Some(spec.kind) { 2 } else { 0 };
            let state = State {
                level: Some(0.3),
                phase: Some(0.12),
                step: Some(2),
                value: Some(0.7),
                ..Default::default()
            };
            solids::solid(spec, &design_values(spec), &state).draw(
                self.screen,
                (x + 13) as f64,
                (b - base - 1 - up) as f64,
                10.2,
                -0.5 + if up != 0 { 0.5 } else { 0.0 },
                0.46,
            );
            areas.push((spec.kind, area(x, y, 26, pitch)));
        }
        areas
    }
    pub fn drawer(
        &mut self,
        hot: Option<usize>,
        now: Option<usize>,
        bounce: f64,
        bin: Option<usize>,
    ) -> Vec<Area> {
        let w = self.screen.w;
        self.screen.rect(LEFT, TOP, w - LEFT, DRAWER, PANEL);
        self.screen
            .rect(LEFT, TOP + DRAWER - 3, w - LEFT, 2, PANEL_LO);
        self.screen.rect(LEFT, TOP + DRAWER - 1, w - LEFT, 1, INK);
        (0..11)
            .map(|i| {
                let a = drawer_cell(w, i);
                let Area { x, y, w, h } = a;
                let b = y + h;
                let lit = now == Some(i);
                self.screen.rect(x, b - 13, w, 13, INK);
                self.screen.rect(
                    x + 1,
                    b - 12,
                    w - 2,
                    5,
                    if lit { Ramp::Gate.shade(4) } else { PANEL_HI },
                );
                self.screen.rect(
                    x + 1,
                    b - 7,
                    w - 2,
                    5,
                    if lit { Ramp::Gate.shade(3) } else { PANEL_LO },
                );
                if bin == Some(i) {
                    self.screen
                        .centred("bin", area(x, y, w, h - 12), Ramp::Gate.shade(2), QUIET);
                } else {
                    let up = if hot == Some(i) {
                        2
                    } else if lit {
                        (3. * bounce).round_ties_even() as i32
                    } else {
                        0
                    };
                    super::super::toys::toy(i).draw(
                        self.screen,
                        (x + w.div_euclid(2)) as f64,
                        (b - 8 - up) as f64,
                        14f64.min(w as f64 * 0.31),
                        if hot == Some(i) { 0. } else { -0.5 },
                        0.46,
                    );
                }
                a
            })
            .collect()
    }

    pub fn footer(&mut self, foot: &Footer<'_>) -> ([Area; 8], Area) {
        let w = self.screen.w;
        let y = self.screen.h - BOTTOM;
        let (areas, name_area) = Footer::areas(w, self.screen.h);
        self.screen.rect(LEFT, y, w - LEFT, BOTTOM, PANEL);
        self.screen.rect(LEFT, y, w - LEFT, 1, INK);
        self.screen.rect(LEFT, y + 1, w - LEFT, 1, PANEL_HI);
        for (i, a) in areas.iter().enumerate() {
            let x = a.x;
            self.screen.rect(x, y + 4, 30, BOTTOM - 6, PANEL_LO);
            self.screen.rect(x + 1, y + 5, 28, BOTTOM - 8, PANEL);
            solids::knob(&State {
                value: Some(foot.macros[i]),
                ..Default::default()
            })
            .draw(self.screen, (x + 20) as f64, (y + 23) as f64, 8.6, 0.0, 0.6);
            self.screen
                .icon(&format!("pips_{}", i + 1), x + 2, y + 6, ICON, QUIET);
        }
        let x = name_area.x - 17;
        self.screen.rect(x - 4, y + 5, 1, BOTTOM - 8, PANEL_LO);
        if let Some(icon) = foot.icon {
            self.screen
                .centred(icon, area(x, y + 2, 15, BOTTOM - 3), ICON, QUIET);
        }
        if let Some(typed) = foot.typed {
            self.screen.rect(x + 17, y + 8, w - x - 22, 17, INK);
            self.screen.rect(x + 18, y + 9, w - x - 24, 15, BRIGHT);
            if typed {
                self.screen.rect(
                    x + 20,
                    y + 11,
                    art::width(foot.name) + 3,
                    11,
                    Ramp::Gate.shade(4),
                );
            }
            self.screen.text(foot.name, x + 22, y + 13, BUBBLE, None);
            self.screen.rect(
                x + 22 + art::width(foot.name) + 1,
                y + 11,
                1,
                11,
                Ramp::Gate.shade(2),
            );
        } else {
            self.screen.text(
                &art::fitted(
                    foot.name,
                    w - x
                        - 26
                        - if !foot.value.is_empty() {
                            art::width(foot.value) + 6
                        } else {
                            0
                        },
                ),
                x + 20,
                y + 13,
                ICON,
                None,
            );
            if !foot.value.is_empty() {
                self.screen.text(
                    foot.value,
                    w - art::width(foot.value) - 6,
                    y + 13,
                    QUIET,
                    None,
                );
            }
        }
        (areas, name_area)
    }
}

/// Shelf presets match the design rather than the engine's initial patch.
pub(crate) fn design_values(spec: &ModuleSpec) -> Vec<f32> {
    spec.params
        .iter()
        .map(|p| match (spec.kind, p.key) {
            ("sequencer", "step_1") => 0.0,
            ("sequencer", "step_2") => 3.0,
            ("sequencer", "step_3") => 7.0,
            ("sequencer", "step_4") => 10.0,
            ("sequencer", "step_5") => 12.0,
            ("sequencer", "step_6") => 10.0,
            ("sequencer", "step_7") => 7.0,
            ("sequencer", "step_8") => 3.0,
            ("filter", "cutoff") => 800.0,
            ("filter", "resonance") => 0.4,
            ("vca", "gain") => 0.0,
            ("mixer", "level_2") => 1.4,
            ("mixer", "level_3") => 0.7,
            ("delay", "time") => 0.22,
            ("reverb", "mix") => 0.3,
            _ => p.default,
        })
        .collect()
}
