//! Logical-dot layout is shared by painting and hit testing.
use super::{
    art,
    mesh::chance,
    palette::{self, *},
    screen::{Area, Screen},
    signs,
    solids::{self, State},
};
use crate::catalogue::{CATALOGUE, ModuleSpec, Signal};

pub(super) mod chrome;
mod overlays;
pub use chrome::{Footer, Header, HeaderKey};

pub const TOP: i32 = 24;
pub const DRAWER: i32 = 48;
pub fn drawer_cell(w: i32, i: usize) -> Area {
    let pitch = 52.min((w - LEFT - 12).div_euclid(11));
    area(
        LEFT + 4 + i as i32 * pitch + if i >= 5 { 6 } else { 0 },
        TOP + 1,
        pitch - 3,
        DRAWER - 5,
    )
}
pub const LEFT: i32 = 60;
pub const BOTTOM: i32 = 32;
pub const TILE: i32 = 72;
pub const RISE: i32 = 26;
pub const STAGE: i32 = 22;
pub const FRONT: i32 = 20;
pub const TALL: i32 = RISE + STAGE + FRONT;
pub(crate) fn area(x: i32, y: i32, w: i32, h: i32) -> Area {
    Area { x, y, w, h }
}
pub(crate) fn rounded(x: f64) -> i32 {
    (x + 0.5).floor() as i32
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: i32,
    pub r: i32,
    pub y: i32,
    pub top: i32,
    pub front: i32,
    pub b: i32,
    pub w: i32,
    pub zoom: f64,
    oy: f64,
}
impl Place {
    pub fn actions(&self) -> [Area; 2] {
        let Area { x: a, y: b, w, .. } = self.selection();
        [
            area(a + w - 39, b - 19, 19, 18),
            area(a + w - 19, b - 19, 19, 18),
        ]
    }

    pub fn icons(&self) -> bool {
        self.zoom >= 0.65
    }
    pub fn low(&self) -> bool {
        self.icons() && self.zoom < 0.9
    }
    pub fn texts(&self) -> bool {
        self.zoom >= 1.6
    }
    pub fn params(&self) -> bool {
        self.zoom >= 0.4
    }

    pub fn bounds(&self) -> Area {
        area(self.x, self.y, self.w, self.b - self.y)
    }
    pub fn base(&self) -> Area {
        area(self.x, self.top, self.w, self.b - self.top)
    }
    pub fn selection(&self) -> Area {
        let pad = if self.zoom >= 0.5 { 7 } else { 4 };
        area(
            self.x - pad,
            self.y - 1,
            self.w + 2 * pad,
            self.b - self.y + 5,
        )
    }
    pub fn module(module: &crate::patch::Module, origin: (f64, f64), zoom: f64) -> Self {
        Self::new(
            origin.0 + module.at[0] as f64 * zoom / 2.0,
            origin.1 + module.at[1] as f64 * zoom / 2.0,
            zoom,
        )
    }
    pub fn new(x: f64, y: f64, zoom: f64) -> Self {
        let (a, r) = (rounded(x), rounded(x + TILE as f64 * zoom));
        Self {
            x: a,
            r,
            y: rounded(y),
            top: rounded(y + RISE as f64 * zoom),
            front: rounded(y + (RISE + STAGE) as f64 * zoom),
            b: rounded(y + TALL as f64 * zoom),
            w: r - a,
            zoom,
            oy: y,
        }
    }
    pub fn port(&self, spec: &ModuleSpec, output: bool, i: usize) -> (i32, i32) {
        let n = if output {
            spec.outputs.len()
        } else {
            spec.inputs.len()
        };
        let y = RISE as f64 + (STAGE + FRONT) as f64 / 2.0 - 1.0
            + (i as f64 - (n as f64 - 1.0) / 2.0) * 10.0;
        (
            if output { self.r + 1 } else { self.x - 2 },
            rounded(self.oy + y * self.zoom),
        )
    }
    pub fn cell(&self, spec: &ModuleSpec, i: usize) -> Area {
        if i >= signs::cell_count(spec) {
            return Area::default();
        }
        if spec.kind == "sequencer" {
            let icons = self.icons();
            let x0 = self.x + 3;
            let y = self.front + 2;
            let h = self.b - self.front - 6;
            let w = (self.w - 6) as f64 / if icons { 9.6 } else { 8.0 };
            if i == 0 {
                return area(x0, y, if icons { (w * 1.6) as i32 } else { 0 }, h);
            }
            let start = x0 as f64 + if icons { w * 1.6 } else { 0.0 };
            let x = (start + (i - 1) as f64 * w) as i32;
            return area(x, y, ((start + i as f64 * w) as i32 - x - 1).max(1), h);
        }
        let n = spec.params.len() as i32;
        if n == 0 {
            return Area::default();
        }
        let inner = self.w - 6;
        let w = inner
            .div_euclid(n)
            .min((if n > 1 { 32.0 } else { 48.0 } * self.zoom) as i32);
        area(
            self.x + 3 + (inner - w * n).div_euclid(2) + i as i32 * w,
            self.front + 1,
            w,
            self.b - self.front - 3,
        )
    }
}
#[derive(Default)]
pub struct Floor {
    key: Option<(i32, i32, f64, f64, f64)>,
    picture: Screen,
}
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub dots: Vec<(i32, i32)>,
    pub dist: Vec<f64>,
}
pub fn route(from: (i32, i32), to: (i32, i32), zoom: f64) -> Route {
    let (x0, y0) = (from.0 as f64, from.1 as f64);
    let (x1, y1) = (to.0 as f64, to.1 as f64);
    let k = ((if x1 < x0 { 35.0 } else { 20.0 }) * zoom).max((x1 - x0).abs() * 0.5);
    let n = ((x1 - x0).abs() + (y1 - y0).abs() + k) as usize * 2 + 40;
    let mut route = Route::default();
    let mut s = 0.0;
    let mut last: Option<(f64, f64)> = None;
    for i in 0..=n {
        let u = i as f64 / n as f64;
        let c = [
            (1.0 - u).powi(3),
            3.0 * u * (1.0 - u).powi(2),
            3.0 * u * u * (1.0 - u),
            u.powi(3),
        ];
        let p = (
            c[0] * x0 + c[1] * (x0 + k) + c[2] * (x1 - k) + c[3] * x1,
            c[0] * y0 + c[1] * y0 + c[2] * y1 + c[3] * y1,
        );
        if let Some(l) = last {
            s += (l.0 - p.0).hypot(l.1 - p.1);
        }
        last = Some(p);
        let q = (rounded(p.0), rounded(p.1));
        if route.dots.last() != Some(&q) {
            route.dots.push(q);
            route.dist.push(s);
        }
    }
    route
}
pub struct Cord<'a> {
    pub signal: Signal,
    /// Signal strength 0..1 at `ago` seconds before the current frame.
    pub wave: &'a dyn Fn(f64) -> f64,
    pub closes_loop: bool,
    pub selected: bool,
}
pub struct Tile<'a> {
    pub place: Place,
    pub spec: &'a ModuleSpec,
    pub values: &'a [f32],
    pub state: &'a State,
    pub used_in: u32,
    pub used_out: u32,
    pub hot: Option<usize>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Rest,
    Hot,
    Down,
    Off,
}
pub struct Painter<'a> {
    pub screen: &'a mut Screen,
    pub time: f64,
    pub zoom: f64,
}
impl Painter<'_> {
    pub fn floor(&mut self, origin: (f64, f64), cache: &mut Floor) {
        let key = (self.screen.w, self.screen.h, origin.0, origin.1, self.zoom);
        if cache.key == Some(key) {
            self.screen.dots.copy_from_slice(&cache.picture.dots);
            return;
        }
        let (ox, oy) = origin;
        let (w, h) = (self.screen.w, self.screen.h);
        self.screen.dots.fill(FLOOR);
        let mut g = 58.0 * self.zoom.max(0.001);
        while g < 40.0 {
            g *= 2.0;
        }
        let corner = |i: i32, j: i32| {
            (
                (i as f64 + chance(&[1, i, j]) * 0.5) * g + ox,
                (j as f64 + chance(&[2, i, j]) * 0.5) * g + oy,
            )
        };
        for j in ((-oy / g).floor() as i32 - 1)..((h as f64 - oy) / g).floor() as i32 + 2 {
            for i in (((LEFT as f64 - ox) / g).floor() as i32 - 1)
                ..((w as f64 - ox) / g).floor() as i32 + 2
            {
                let (a, b, c, d) = (
                    corner(i, j),
                    corner(i + 1, j),
                    corner(i + 1, j + 1),
                    corner(i, j + 1),
                );
                for (k, tri) in [[a, b, c], [a, c, d]].into_iter().enumerate() {
                    let q = chance(&[3, i, j, k as i32]);
                    if q <= 0.34 {
                        continue;
                    }
                    let xa = tri.iter().map(|p| p.0.floor() as i32).min().unwrap().max(0);
                    let xb = tri
                        .iter()
                        .map(|p| p.0.ceil() as i32 + 1)
                        .max()
                        .unwrap()
                        .min(w);
                    let ya = tri.iter().map(|p| p.1.floor() as i32).min().unwrap().max(0);
                    let yb = tri
                        .iter()
                        .map(|p| p.1.ceil() as i32 + 1)
                        .max()
                        .unwrap()
                        .min(h);
                    for y in ya..yb {
                        for x in xa..xb {
                            if (q > 0.62 && (x + y).rem_euclid(2) != 0)
                                || (q <= 0.62 && (x.rem_euclid(2) != 0 || y.rem_euclid(2) != 0))
                            {
                                continue;
                            }
                            if (0..3).all(|k| {
                                let (x0, y0) = tri[k];
                                let (x1, y1) = tri[(k + 1) % 3];
                                (x as f64 - x0) * (y1 - y0) - (y as f64 - y0) * (x1 - x0) <= 0.0
                            }) {
                                self.screen.dot(x, y, FLOOR2);
                            }
                        }
                    }
                }
            }
        }
        let mut g = 17.0 * self.zoom.max(0.001);
        while g < 7.0 {
            g *= 2.0;
        }
        for y in ((TOP as f64 - oy) / g).floor() as i32..=((h as f64 - oy) / g).floor() as i32 {
            for x in ((LEFT as f64 - ox) / g).floor() as i32..=((w as f64 - ox) / g).floor() as i32
            {
                self.screen
                    .dot(rounded(ox + x as f64 * g), rounded(oy + y as f64 * g), DOT);
            }
        }
        cache.key = Some(key);
        cache.picture = self.screen.clone();
    }
    pub fn cable(&mut self, route: &Route, cord: &Cord<'_>) {
        let thin = self.zoom < 0.5;
        for &(x, y) in &route.dots {
            for dx in -1..if thin { 2 } else { 3 } {
                for dy in if thin { 1 } else { 2 }..if thin { 3 } else { 5 } {
                    if (x + dx + y + dy).rem_euclid(2) == 0 {
                        self.screen.dot(x + dx, y + dy, SHADOW);
                    }
                }
            }
        }
        let ring: &[(i32, i32)] = if thin {
            &[(-1, 0), (1, 0), (0, -1), (0, 1)]
        } else {
            &[
                (-2, 0),
                (2, 0),
                (0, -2),
                (0, 2),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
                (-1, 0),
                (1, 0),
                (0, 1),
                (0, -1),
            ]
        };
        for &(x, y) in &route.dots {
            for &(dx, dy) in ring {
                self.screen.dot(x + dx, y + dy, INK);
            }
        }
        let f = palette::signal(cord.signal).shade(0);
        for (&(x, y), &d) in route.dots.iter().zip(&route.dist) {
            let v = (cord.wave)(d / (90.0 * self.zoom));
            let mut c = f + 1 + (v.clamp(0.0, 1.0) * 4.0).round_ties_even() as u8;
            if cord.closes_loop && (d / (7.0 * self.zoom).max(4.0)) as i32 % 2 != 0 {
                c = INK;
            }
            if cord.selected {
                c = if ((d - self.time * 24.0) as i32).div_euclid(4).rem_euclid(2) != 0 {
                    BRIGHT
                } else {
                    Ramp::Gate.shade(2)
                };
            }
            if thin {
                self.screen.dot(x, y, c);
            } else {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
                    self.screen.dot(
                        x + dx,
                        y + dy,
                        if dy <= 0 || c < 16 { c } else { f.max(c - 1) },
                    );
                }
            }
        }
    }
    pub fn socket(&mut self, x: i32, y: i32, signal: Signal, used: bool, hot: bool) {
        let f = palette::signal(signal).shade(0);
        let kind = match signal {
            Signal::Audio => "audio",
            Signal::Control => "control",
            Signal::Gate => "gate",
        };
        if self.zoom < 0.5 {
            self.screen.rect(x - 2, y - 2, 5, 5, INK);
            self.screen.rect(
                x - 1,
                y - 1,
                3,
                3,
                if used && !hot { f + 3 } else { BRIGHT },
            );
            return;
        }
        if self.zoom < 0.85 {
            self.screen
                .icon(&format!("ring_{kind}"), x - 3, y - 3, INK, QUIET);
            self.screen.icon(
                &format!("small_{kind}"),
                x - 2,
                y - 2,
                if !used || hot { BRIGHT } else { f + 3 },
                QUIET,
            );
            self.screen.dot(x, y, if !used { INK } else { f + 1 });
            return;
        }
        let name = format!("port_{kind}");
        let r = art::icon(&name);
        if hot {
            self.screen.icon(&name, x - 3, y - 4, INK, QUIET);
        }
        for j in 0..r.h {
            for i in 0..r.w {
                if r.dots[(j * r.w + i) as usize] == 1 {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        self.screen.dot(x - 3 + i + dx, y - 3 + j + dy, INK);
                    }
                }
            }
        }
        self.screen.icon(
            &name,
            x - 3,
            y - 3,
            if !used || hot { BRIGHT } else { f + 3 },
            QUIET,
        );
        self.screen
            .rect(x - 1, y - 1, 3, 3, if !used { INK } else { f + 1 });
        if used {
            self.screen.dot(x - 1, y - 1, f + 5);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn gauge(&mut self, x: i32, y: i32, w: i32, v: f64, colour: u8, both: bool, low: bool) {
        let h = if low { 2 } else { 3 };
        self.screen.rect(x, y, w, h, TRACK);
        // ParamSpec normalizes in f32; keep its half-dot ties in that precision.
        let at = ((v.clamp(0.0, 1.0) as f32) * (w - 1) as f32).round_ties_even() as i32;
        if both {
            let mid = (w - 1).div_euclid(2);
            self.screen
                .rect(x + mid.min(at), y, (at - mid).abs() + 1, h, colour);
            if !low {
                self.screen.dot(x + mid, y - 1, QUIET);
                self.screen.dot(x + mid, y + h, QUIET);
            }
        } else {
            self.screen.rect(x, y, at, h, colour);
        }
        self.screen.rect(
            x + at,
            if low { y } else { y - 1 },
            1,
            if low { h } else { h + 2 },
            ICON,
        );
    }
    pub fn tile(&mut self, tile: &Tile<'_>) {
        let bx = tile.place;
        let spec = tile.spec;
        let z = self.zoom;
        let f = palette::group(spec.group).shade(0);
        let stage = palette::stage(spec.group);
        self.screen.stipple(
            area(bx.x + 4, bx.b, bx.w, if z >= 0.5 { 4 } else { 2 }),
            SHADOW,
            0,
        );
        self.screen.stipple(
            area(
                bx.r,
                bx.top + 5,
                if z >= 0.5 { 4 } else { 2 },
                bx.b - bx.top - 5,
            ),
            SHADOW,
            0,
        );
        let cut = 1.max((4.0 * z) as i32);
        let depth = bx.front - bx.top;
        for j in 0..depth {
            let i = 0.max(cut - j);
            self.screen.rect(bx.x + i, bx.top + j, bx.w - 2 * i, 1, INK);
            if j != 0 {
                self.screen
                    .rect(bx.x + i + 1, bx.top + j, bx.w - 2 * i - 2, 1, stage);
                if j as f64 > depth as f64 * 0.7 {
                    for q in bx.x + i + 1..bx.r - i - 1 {
                        if (q + bx.top + j).rem_euclid(2) == 0 {
                            self.screen.dot(q, bx.top + j, stage + 1);
                        }
                    }
                }
            }
        }
        let h = bx.b - bx.front;
        self.screen.rect(bx.x, bx.front, bx.w, h, INK);
        let lip = if z >= 0.5 { 2 } else { 1 };
        self.screen.rect(bx.x + 1, bx.front, bx.w - 2, h - 1, FACE);
        self.screen.rect(bx.x + 1, bx.front, bx.w - 2, 1, PANEL_HI);
        self.screen
            .rect(bx.x + 1, bx.b - 1 - lip, bx.w - 2, lip, FACE_LO);
        let icons = bx.icons();
        let texts = bx.texts();
        let low = bx.low();
        if spec.kind == "sequencer" && bx.params() {
            let steps = tile
                .values
                .first()
                .copied()
                .unwrap_or(spec.params[0].default);
            if icons {
                self.screen.centred("steps", bx.cell(spec, 0), ICON, QUIET);
            }
            for i in 0..8 {
                let a = bx.cell(spec, i + 1);
                self.screen.rect(a.x, a.y, a.w, a.h, TRACK);
                let v = tile
                    .values
                    .get(i + 1)
                    .copied()
                    .unwrap_or(spec.params[i + 1].default)
                    .min(36.) as f64
                    / 36.0;
                let q = (v.abs() * (a.h as f64 / 2.0 - 0.5)).round_ties_even() as i32;
                let c = if (i as f32) < steps {
                    if tile.state.step == Some(i) {
                        Ramp::Gate.shade(3)
                    } else {
                        f + 2
                    }
                } else {
                    FACE_LO
                };
                self.screen.rect(
                    a.x,
                    a.y + a.h.div_euclid(2) - if v > 0.0 { q } else { 0 },
                    a.w,
                    q + 1,
                    c,
                );
            }
        } else if bx.params() {
            for (i, c) in signs::cells(spec, tile.values).iter().enumerate() {
                let a = bx.cell(spec, i);
                let (x, w, hh) = (a.x, a.w, a.h);
                let mut y = a.y;
                if tile.hot == Some(i) {
                    self.screen.rect(x, y, w, hh, HOT);
                }
                if low {
                    self.screen
                        .centred(c.icon, area(x, y, w, hh - 1), ICON, QUIET);
                    y = bx.b - 3;
                } else {
                    let room = 3 + if icons { 12 } else { 0 } + if texts { 10 } else { 0 };
                    y += 0.max((hh - room).div_euclid(2));
                    if icons {
                        self.screen.centred(c.icon, area(x, y, w, 10), ICON, QUIET);
                        y += 12;
                    }
                }
                if !c.choices.is_empty() {
                    let n = c.choices.len() as i32;
                    let step = 4.min((w - 1).div_euclid(n));
                    let q = x + (w - n * step + 1).div_euclid(2);
                    for j in 0..n {
                        self.screen.rect(
                            q + j * step,
                            y,
                            1.max(step - 1),
                            if low { 2 } else { 3 },
                            if j as usize == c.selected {
                                f + 2
                            } else {
                                TRACK
                            },
                        );
                    }
                } else {
                    self.gauge(x + 1, y, w - 2, c.unit, f + 2, c.both, low);
                    if texts {
                        let s = if art::width(&c.text) <= w - 2 {
                            &c.text
                        } else {
                            c.text.split(' ').next().unwrap()
                        };
                        self.screen.text(
                            s,
                            x + (w - art::width(s) + 1).div_euclid(2),
                            y + 6,
                            ICON,
                            None,
                        );
                    }
                }
            }
        }
        solids::solid(spec, tile.values, tile.state).draw(
            self.screen,
            (bx.x + bx.r) as f64 / 2.0,
            bx.top as f64 + 0.6 * depth as f64,
            20.5 * z,
            tile.state.yaw.unwrap_or(-0.5),
            0.46,
        );
        for (out, used, ports) in [
            (false, tile.used_in, spec.inputs),
            (true, tile.used_out, spec.outputs),
        ] {
            for (i, p) in ports.iter().enumerate() {
                let (x, y) = bx.port(spec, out, i);
                self.socket(x, y, p.signal, used & (1 << i) != 0, false);
            }
        }
    }
}
