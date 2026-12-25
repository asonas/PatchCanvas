use crate::{
    Shared,
    catalogue::*,
    document::{Notice, Snapshot},
    layout,
    patch::*,
};
use ferritron::gpu_view::{
    Button, Cursor, FileDialog, FileRequest, FngEditor, Input, Key, Modifiers, RedrawHandle, Ui,
    fng::*,
};
use std::{
    cell::Cell,
    sync::Arc,
    time::{Duration, Instant},
};

mod interaction;
mod paint;
#[cfg(test)]
mod tests;

const BG: u32 = 0x0c0f11;
const PANEL: u32 = 0x161618;
const BORDER: u32 = 0x26292d;
const TITLE: u32 = 0xdbdee0;
const LABEL: u32 = 0x85888b;
const VALUE: u32 = 0xc4c6c8;
const RED: u32 = 0xdf3841;
const SCROLL_POINTS: f32 = if cfg!(target_os = "macos") {
    10.0
} else {
    40.0
};

#[derive(Clone, Debug, PartialEq)]
struct Socket {
    port: Port,
    output: bool,
}

#[derive(Clone)]
enum Action {
    New,
    Open,
    Save(bool),
    Undo,
    Redo,
    Reload,
    Keep,
    Run,
    Host(&'static str, Rect),
    Add(&'static str),
    Rename(String),
    Value(String, usize),
    Slider(String, usize, Rect),
    Choice(String, usize, usize),
    Disconnect(Cable),
    Duplicate,
    Delete,
    Zoom,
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
        last_y: f32,
        unit: f32,
        moved: bool,
    },
    Slider {
        id: String,
        param: usize,
        track: Rect,
    },
    Host {
        key: &'static str,
        track: Rect,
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
    inspector: bool,
    spec: &'static ModuleSpec,
}

pub struct Editor {
    fonts: Fonts,
    regular: FontChain,
    bold: FontChain,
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
    left_scroll: f32,
    right_scroll: f32,
    left_height: f32,
    right_height: f32,
    notice: Option<Notice>,
    confirm: Option<(bool, u64)>,
    kept_disk: Option<u64>,
    request: Option<(FileRequest, bool, u64)>,
    run: bool,
    peaks: [f32; 2],
    bars: [f32; 2],
    meter_time: Instant,
    revision: Cell<u64>,
    last_size: [f32; 2],
}

impl Editor {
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

    fn controls(&self, ui: &Ui) -> Vec<&'static str> {
        let mut lines = vec![
            Self::message(ui, "Drag background: pan", "背景をドラッグ: 移動"),
            Self::message(ui, "Shift + drag: select", "Shift + ドラッグ: 範囲選択"),
            Self::message(
                ui,
                "Cmd/Ctrl + wheel: zoom",
                "Cmd/Ctrl + スクロール: 拡大縮小",
            ),
            Self::message(
                ui,
                "F: fit   Cmd/Ctrl+0: 100%",
                "F: 全体表示  Cmd/Ctrl+0: 100%",
            ),
            Self::message(ui, "Delete: remove", "Delete: 削除"),
            Self::message(ui, "Cmd/Ctrl+D: duplicate", "Cmd/Ctrl+D: 複製"),
            Self::message(ui, "Cmd/Ctrl+Z: undo", "Cmd/Ctrl+Z: 取り消し"),
        ];
        if self.standalone() {
            lines.extend([
                Self::message(ui, "Cmd/Ctrl+S: save", "Cmd/Ctrl+S: 保存"),
                Self::message(
                    ui,
                    "Shift+Cmd/Ctrl+S: save as",
                    "Shift+Cmd/Ctrl+S: 別名で保存",
                ),
                Self::message(ui, "Cmd/Ctrl+O: open", "Cmd/Ctrl+O: 開く"),
                Self::message(ui, "Space: toggle RUN", "Space: RUN 切り替え"),
            ]);
        }
        lines
    }

    fn canvas(ui: &Ui) -> Rect {
        let (left, right) = if ui.width() < 1100.0 {
            (180.0, 230.0)
        } else {
            (220.0, 270.0)
        };
        Rect::new(
            left,
            56.0,
            (ui.width() as f32 - left - right).max(1.0),
            (ui.height() as f32 - 56.0).max(1.0),
        )
    }

    fn world(&self, p: Point) -> Point {
        (p - self.pan) * (1.0 / self.zoom)
    }

    fn screen(&self, p: Point) -> Point {
        self.pan + p * self.zoom
    }

    fn fit(&mut self, patch: &Patch, ui: &Ui, initial: bool) {
        let c = Self::canvas(ui);
        if let Some([x, y, w, h]) = layout::bounds(patch) {
            self.zoom = ((c.w - 48.0) / w)
                .min((c.h - 48.0) / h)
                .clamp(if initial { 0.6 } else { 0.25 }, 1.0);
            self.pan = Point::new(
                c.x + 24.0 - x * self.zoom,
                c.center().y - (y + h / 2.0) * self.zoom,
            );
        } else {
            self.zoom = 1.0;
            self.pan = c.center();
        }
        self.fitted = true;
    }

    fn zoom_at(&mut self, at: Point, zoom: f32) {
        let p = self.world(at);
        self.zoom = zoom.clamp(0.25, 3.0);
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
            let snap = s.document.snapshot();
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

    fn socket_at(patch: &Patch, socket: &Socket) -> Option<Point> {
        let m = patch.module(&socket.port.module)?;
        let at = if socket.output {
            layout::output_at(m, socket.port.port)
        } else {
            layout::input_at(m, socket.port.port)
        };
        Some(Point::new(at[0], at[1]))
    }

    fn port_hit(
        &self,
        patch: &Patch,
        point: Point,
        radius: f32,
        direction: Option<bool>,
    ) -> Option<Socket> {
        let mut best = radius;
        let mut found = None;
        for m in patch.modules.iter().rev() {
            for output in [false, true] {
                if direction.is_some_and(|d| d != output) {
                    continue;
                }
                let ports = if output {
                    m.spec.outputs
                } else {
                    m.spec.inputs
                };
                for i in 0..ports.len() {
                    let at = if output {
                        layout::output_at(m, i)
                    } else {
                        layout::input_at(m, i)
                    };
                    let p = self.screen(Point::new(at[0], at[1]));
                    let d = (p - point).length();
                    if d <= best {
                        best = d;
                        found = Some((m.id.as_str(), i, output));
                    }
                }
            }
        }
        found.map(|(module, port, output)| Socket {
            port: Port {
                module: module.into(),
                port,
            },
            output,
        })
    }

    fn node_hit<'a>(&self, patch: &'a Patch, point: Point) -> Option<&'a Module> {
        let p = self.world(point);
        patch
            .modules
            .iter()
            .rev()
            .find(|m| node_rect(m).contains(p))
    }

    fn target(&self, patch: &Patch, fixed: &Socket) -> Option<Socket> {
        if let Some(port) = self.port_hit(patch, self.pointer, 16.0, Some(!fixed.output)) {
            return Some(port);
        }
        // A wrong-direction socket must not fall through to the node body.
        if self.port_hit(patch, self.pointer, 10.0, None).is_some() {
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
        let spec = crate::catalogue::spec(kind).unwrap();
        let mut pos = at - Point::new(layout::WIDTH / 2.0, layout::size(spec)[1] / 2.0);
        let p = s.document.snapshot().patch;
        for _ in 0..p.modules.len() + 1 {
            if !p.modules.iter().any(|m| {
                node_rect(m)
                    .intersect(&Rect::new(
                        pos.x,
                        pos.y,
                        layout::WIDTH,
                        layout::size(spec)[1],
                    ))
                    .w
                    > 0.0
            }) {
                break;
            }
            pos = pos + Point::new(24.0, 24.0);
        }
        let id = s.document.edit(|p| p.add(kind, [pos.x, pos.y]));
        self.last_selected = Some(id.clone());
        self.selected = vec![id];
        self.cable = None;
        self.right_scroll = 0.0;
        self.refresh(ui);
    }
}

impl FngEditor for Editor {
    fn new(ui: &Ui) -> Self {
        let mut fonts = Fonts::new();
        let query = FontQuery {
            families: &["Menlo"],
            generic: Generic::Monospace,
            language: Some("ja"),
            ..Default::default()
        };
        let regular = fonts.query(&query);
        let mut bold = fonts.query(&FontQuery {
            weight: 700,
            ..query
        });
        // CoreText can resolve a collection to its regular face when names are absent.
        #[cfg(target_os = "macos")]
        if fonts.get(bold.0[0]).is_some_and(|f| f.weight() < 600)
            && let Ok(ids) = fonts.register_file("/System/Library/Fonts/Menlo.ttc")
            && let Some(id) = ids.into_iter().find(|&id| {
                fonts
                    .get(id)
                    .is_some_and(|f| f.weight() == 700 && !f.is_italic())
            })
        {
            bold.0.insert(0, id);
        }
        let mut editor = Self {
            fonts,
            regular,
            bold,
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
            left_scroll: 0.0,
            right_scroll: 0.0,
            left_height: 0.0,
            right_height: 0.0,
            notice: None,
            confirm: None,
            kept_disk: None,
            request: None,
            run: false,
            peaks: [0.0; 2],
            bars: [0.0; 2],
            meter_time: Instant::now(),
            revision: Cell::new(0),
            last_size: [ui.width() as f32, ui.height() as f32],
        };
        editor.refresh(ui);
        editor
    }

    fn background(&self) -> Color {
        Color::hex(BG)
    }

    fn draw(&mut self, scene: &mut Scene, ui: &Ui) {
        let size = [ui.width() as f32, ui.height() as f32];
        if size != self.last_size {
            if self.fitted {
                let (l, r) = if self.last_size[0] < 1100.0 {
                    (180.0, 230.0)
                } else {
                    (220.0, 270.0)
                };
                let old = Point::new(
                    (l + self.last_size[0] - r) * 0.5,
                    (56.0 + self.last_size[1]) * 0.5,
                );
                self.pan = self.pan + Self::canvas(ui).center() - old;
            }
            self.last_size = size;
        }
        self.receive_file(ui);
        self.refresh(ui);
        scene.fill_rect(
            Rect::new(0.0, 0.0, ui.width() as f32, ui.height() as f32),
            Color::hex(BG),
        );
        let Some(snap) = self.snapshot.clone() else {
            return;
        };
        self.hits.clear();
        self.paint_canvas(scene, ui, &snap.patch);
        self.paint_left(scene, ui, &snap.patch);
        self.paint_right(scene, ui, &snap);
        self.paint_top(scene, ui, &snap);
        self.paint_typing(scene, ui);
    }

    fn input(&mut self, event: &Input, ui: &Ui) -> bool {
        self.handle(event, ui)
    }

    fn wants_key(&self, key: Key, m: Modifiers) -> bool {
        (self.typing.is_some() && !m.ctrl)
            || matches!(key, Key::Delete | Key::Backspace | Key::Escape)
            || (m.ctrl && matches!(key, Key::Character('Z' | 'D' | 'A' | '0')))
            || (self.standalone() && m.ctrl && matches!(key, Key::Character('S' | 'O')))
            || (self.standalone() && !m.ctrl && !m.alt && key == Key::Space)
            || (!m.ctrl && !m.alt && key == Key::Character('F'))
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
            None
        }
    }
}

fn node_rect(m: &Module) -> Rect {
    let [w, h] = layout::size(m.spec);
    Rect::new(m.at[0], m.at[1], w, h)
}

fn curve(a: Point, b: Point) -> [Point; 4] {
    let d = ((b.x - a.x).abs() * 0.5).max(if b.x < a.x { 70.0 } else { 40.0 });
    [a, a + Point::new(d, 0.0), b - Point::new(d, 0.0), b]
}

fn bezier(c: [Point; 4], t: f32) -> Point {
    let a = c[0].lerp(c[1], t);
    let b = c[1].lerp(c[2], t);
    let d = c[2].lerp(c[3], t);
    a.lerp(b, t).lerp(b.lerp(d, t), t)
}
