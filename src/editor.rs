use crate::{
    Shared,
    catalogue::*,
    document::{Notice, Snapshot},
    layout,
    patch::*,
};
use ferritron::gpu_view::{
    Button, Cursor, FileDialog, FileRequest, Input, Key, Modifiers, RedrawHandle, Ui,
    fng::{Point, Rect},
};
use std::{
    cell::Cell,
    sync::Arc,
    time::{Duration, Instant},
};

mod files;
mod geometry;
mod interaction;
mod live;
pub mod picture;
mod status;
use crate::look::{
    paint::{BOTTOM, Floor, LEFT, Place, TALL, TILE, TOP},
    palette::{DAY, NIGHT, Palette},
    screen::{Area, Screen},
    view::{DotEditor, Grid},
};
use live::Live;
mod paint;
#[cfg(test)]
mod tests;

const SCROLL_POINTS: f32 = if cfg!(target_os = "macos") { 5.0 } else { 20.0 };
const MIN_ZOOM: f32 = 0.25;

#[derive(Clone, Debug, PartialEq)]
struct Socket {
    port: Port,
    output: bool,
}

#[derive(Clone)]
enum Action {
    New,
    Open,
    Drawer,
    Preset(usize),
    Save(bool),
    Undo,
    Redo,
    Reload,
    Keep,
    Run,
    Host(&'static str, Rect),
    Add(&'static str),
    Rename(String),
    Choice(String, usize, usize),
    Disconnect(Cable),
    Duplicate,
    Delete,
    Zoom,
    Arrange,
    Theme,
    Help,
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Confirm {
    New,
    Open,
    Preset(usize),
}

struct Hit {
    rect: Rect,
    action: Action,
}

enum Drag {
    Pan {
        start: Point,
        pan: Point,
        button: Button,
    },
    Nodes {
        start: Point,
        original: Vec<(String, [f32; 2])>,
        moved: bool,
    },
    Value {
        id: String,
        param: usize,
        last: Point,
        unit: f32,
        moved: bool,
    },
    Host {
        key: &'static str,
        track: Rect,
        last: Point,
        unit: f64,
    },
    Cable {
        fixed: Socket,
        removed: Option<Cable>,
    },
    Marquee {
        start: Point,
        base: Vec<String>,
    },
    Add {
        kind: &'static str,
        start: Point,
    },
}

struct Typing {
    id: String,
    param: Option<usize>,
    text: String,
    caret: usize,
    select_all: bool,
    rect: Rect,
    spec: &'static ModuleSpec,
}

pub struct Editor {
    shared: Option<Arc<Shared>>,
    redraw: RedrawHandle,
    snapshot: Option<Snapshot>,
    feedback: Vec<bool>,
    selected: Vec<String>,
    cable: Option<Cable>,
    last_selected: Option<String>,
    zoom: f32,
    pan: Point,
    fitted: bool,
    pointer: Point,
    drag: Option<Drag>,
    typing: Option<Typing>,
    hits: Vec<Hit>,
    gesture_before: Option<Arc<Patch>>,
    notice: Option<Notice>,
    confirm: Option<(Confirm, u64)>,
    kept_disk: Option<u64>,
    request: Option<(FileRequest, bool, u64)>,
    run: bool,
    peaks: [f32; 2],
    bars: [f32; 2],
    meter_time: Duration,
    load: f32,
    revision: Cell<u64>,
    last_size: [f32; 2],
    live: Live,
    floor: Floor,
    night: bool,
    sheet: bool,
    drawer: bool,
    choices: Option<(String, usize)>,
    dismissed: Option<Notice>,
    changed: bool,
    started: Instant,
    host_values: [f64; 10],
    frame_time: Option<Duration>,
    fresh: Option<Duration>,
}

impl Editor {
    fn now(&self) -> Duration {
        self.frame_time.unwrap_or_else(|| self.started.elapsed())
    }

    fn standalone(&self) -> bool {
        self.shared
            .as_ref()
            .is_some_and(|s| s.standalone.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn message<'a>(ui: &Ui, en: &'a str, ja: &'a str) -> &'a str {
        if ui.language().starts_with("ja") {
            ja
        } else {
            en
        }
    }

    fn canvas(&self, ui: &Ui) -> Rect {
        let g = Grid::of(ui);
        let top = TOP
            + if self.drawer {
                crate::look::paint::DRAWER
            } else {
                0
            };
        Rect::new(
            LEFT as f32,
            top as f32,
            (g.w - LEFT).max(1) as f32,
            (g.h - top - BOTTOM).max(1) as f32,
        )
    }

    fn world(&self, p: Point) -> Point {
        (p - self.pan) * (1.0 / self.zoom)
    }

    #[cfg(test)]
    fn screen(&self, p: Point) -> Point {
        self.pan + p * self.zoom
    }

    fn fit(&mut self, patch: &Patch, ui: &Ui, initial: bool) {
        let c = self.canvas(ui);
        if let Some([x, y, w, h]) = layout::bounds(patch) {
            self.zoom = ((c.w - 24.0) / w).min((c.h - 24.0) / h).clamp(
                if initial && !self.drawer {
                    0.4
                } else {
                    MIN_ZOOM
                },
                1.0,
            );
            self.pan = Point::new(
                c.center().x - (x + w / 2.0) * self.zoom,
                c.center().y - (y + h / 2.0) * self.zoom,
            );
        } else {
            self.zoom = 1.0;
            self.pan = c.center();
        }
        self.fitted = true;
    }

    fn toggle_drawer(&mut self, ui: &Ui) {
        let patch = self.snapshot.as_ref().map(|s| s.patch.clone());
        let (zoom, pan, fitted) = (self.zoom, self.pan, self.fitted);
        let at_fit = patch.as_ref().is_some_and(|p| {
            let same = [false, true].into_iter().any(|initial| {
                self.fit(p, ui, initial);
                (self.zoom - zoom).abs() < 0.0001 && (self.pan - pan).length() < 0.01
            });
            self.zoom = zoom;
            self.pan = pan;
            self.fitted = fitted;
            same
        });
        self.drawer = !self.drawer;
        if at_fit && let Some(p) = patch {
            self.fit(&p, ui, false);
        }
        self.changed = true;
    }

    fn zoom_at(&mut self, at: Point, zoom: f32) {
        let p = self.world(at);
        self.zoom = zoom.clamp(MIN_ZOOM, 3.0);
        self.pan = at - p * self.zoom;
    }

    fn refresh(&mut self, ui: &Ui) {
        self.shared = ui.instance().and_then(|i| i.shared::<Shared>());
        let Some(s) = self.shared.clone() else {
            self.snapshot = None;
            return;
        };
        if self
            .snapshot
            .as_ref()
            .is_none_or(|v| v.revision != s.document.revision())
        {
            self.changed = true;
            let snap = s.document.snapshot();
            if self
                .snapshot
                .as_ref()
                .is_some_and(|old| old.reloaded != snap.reloaded)
            {
                self.fresh = Some(self.now() + Duration::from_secs(2));
                self.notice = None;
            }
            self.feedback = snap.patch.feedback_cables();
            self.selected.retain(|id| snap.patch.module(id).is_some());
            if self
                .cable
                .as_ref()
                .is_some_and(|c| !snap.patch.cables.contains(c))
            {
                self.cable = None;
            }
            self.revision.set(snap.revision);
            self.snapshot = Some(snap);
        }
        if !self.fitted
            && let Some(snap) = &self.snapshot
        {
            let p = snap.patch.clone();
            self.fit(&p, ui, true);
        }
        self.run = ui.value("run") >= 0.5;
    }

    fn target(&self, patch: &Patch, fixed: &Socket) -> Option<Socket> {
        if let Some(port) = self.port_hit(patch, self.pointer, 9.0, Some(!fixed.output)) {
            return Some(port);
        }
        // A wrong-direction socket must not fall through to the node body.
        if self
            .port_hit(patch, self.pointer, self.port_radius(), None)
            .is_some()
        {
            return None;
        }
        let m = self.node_hit(patch, self.pointer)?;
        let ports = if fixed.output {
            m.spec.inputs
        } else {
            m.spec.outputs
        };
        (0..ports.len())
            .find(|&i| {
                let p = Port {
                    module: m.id.clone(),
                    port: i,
                };
                !patch
                    .cables
                    .iter()
                    .any(|c| if fixed.output { c.to == p } else { c.from == p })
            })
            .map(|port| Socket {
                port: Port {
                    module: m.id.clone(),
                    port,
                },
                output: !fixed.output,
            })
    }

    fn add(&mut self, kind: &'static str, at: Point, ui: &Ui) {
        let Some(s) = &self.shared else {
            return;
        };
        let mut pos = at - Point::new(TILE as f32 / 2.0, TALL as f32 / 2.0);
        let p = s.document.snapshot().patch;
        loop {
            let candidate = Rect::new(pos.x, pos.y, TILE as f32, TALL as f32);
            if !p
                .modules
                .iter()
                .any(|m| !node_rect(m).intersect(&candidate).is_empty())
            {
                break;
            }
            pos = pos + Point::new(24.0, 24.0);
        }
        let id = s
            .document
            .edit(|p| p.add(kind, [pos.x.round() * 2.0, pos.y.round() * 2.0]));
        self.last_selected = Some(id.clone());
        self.selected = vec![id];
        self.cable = None;
        self.refresh(ui);
    }
}

impl Editor {
    fn with_theme(ui: &Ui, night: bool) -> Self {
        let mut editor = Self {
            shared: None,
            redraw: ui.redraw_handle(),
            snapshot: None,
            feedback: vec![],
            selected: vec![],
            cable: None,
            last_selected: None,
            zoom: 1.0,
            pan: Point::ZERO,
            fitted: false,
            pointer: Point::new(-1.0, -1.0),
            drag: None,
            typing: None,
            hits: Vec::with_capacity(128),
            gesture_before: None,
            notice: None,
            confirm: None,
            kept_disk: None,
            request: None,
            run: false,
            peaks: [0.0; 2],
            bars: [0.0; 2],
            meter_time: Duration::ZERO,
            load: 0.0,
            revision: Cell::new(0),
            last_size: [Grid::of(ui).w as f32, Grid::of(ui).h as f32],
            live: Live::new(),
            floor: Floor::default(),
            night,
            sheet: false,
            drawer: false,
            choices: None,
            dismissed: None,
            changed: true,
            started: Instant::now(),
            host_values: [f64::NAN; 10],
            frame_time: None,
            fresh: None,
        };
        editor.refresh(ui);
        editor
    }
}

impl DotEditor for Editor {
    fn new(ui: &Ui) -> Self {
        let mut e = Self::with_theme(ui, Self::load_theme(ui));
        if e.snapshot
            .as_ref()
            .is_some_and(|s| !s.dirty && s.preset.is_some())
        {
            e.drawer = true;
            let p = e.snapshot.as_ref().unwrap().patch.clone();
            e.fit(&p, ui, true);
        }
        e
    }

    fn palette(&self) -> &'static Palette {
        if self.night { &NIGHT } else { &DAY }
    }

    fn draw(&mut self, screen: &mut Screen, ui: &Ui) {
        let size = [screen.w as f32, screen.h as f32];
        let resized = size != self.last_size;
        if resized && self.fitted {
            self.pan = self.pan
                + Point::new(
                    (size[0] - self.last_size[0]) / 2.0,
                    (size[1] - self.last_size[1]) / 2.0,
                );
        }
        if self.fresh.is_some_and(|until| self.now() >= until) {
            self.fresh = None;
            self.changed = true;
        }
        self.receive_file(ui);
        let revision = self.revision.get();
        self.refresh(ui);
        let values = std::array::from_fn(|i| ui.value(HOST_KEYS[i]));
        let now = self.now();
        let played = self
            .shared
            .as_ref()
            .zip(self.snapshot.as_ref())
            .is_some_and(|(s, p)| self.live.update(&s.link, &p.patch, now));
        let meters = self.update_meters(self.now());
        if !self.changed
            && !resized
            && revision == self.revision.get()
            && values == self.host_values
            && !played
            && !meters
        {
            return;
        }
        self.last_size = size;
        self.host_values = values;
        self.changed = false;
        self.paint(screen, ui);
    }

    fn input(&mut self, event: &Input, ui: &Ui) -> bool {
        self.handle(event, ui)
    }

    fn wants_key(&self, key: Key, m: Modifiers) -> bool {
        self.sheet
            || (self.typing.is_some() && !m.ctrl)
            || matches!(key, Key::Delete | Key::Backspace | Key::Escape)
            || (m.ctrl && matches!(key, Key::Character('Z' | 'D' | 'A' | '0')))
            || (self.standalone() && m.ctrl && matches!(key, Key::Character('S' | 'O')))
            || (self.standalone() && !m.ctrl && !m.alt && key == Key::Space)
            || (self.standalone()
                && !m.ctrl
                && !m.alt
                && matches!(key, Key::Character('F' | 'L' | 'P')))
    }

    fn next_frame(&self) -> Option<Duration> {
        if let Some(s) = &self.shared
            && s.document.revision() != self.revision.get()
        {
            self.redraw.request();
        }
        if self.drag.is_some() {
            Some(Duration::ZERO)
        } else if self.run {
            Some(Duration::from_secs_f64(1.0 / 30.0))
        } else {
            self.fresh.map(|until| until.saturating_sub(self.now()))
        }
    }
}

const HOST_KEYS: [&str; 10] = [
    "run", "level", "macro1", "macro2", "macro3", "macro4", "macro5", "macro6", "macro7", "macro8",
];

fn node_rect(m: &Module) -> Rect {
    let b = Place::module(m, (0.0, 0.0), 1.0);
    rect(b.bounds())
}
fn rect(a: Area) -> Rect {
    Rect::new(a.x as f32, a.y as f32, a.w as f32, a.h as f32)
}
