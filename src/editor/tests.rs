use super::*;
use crate::PatchCanvas;
use ferritron::testing::Harness;
mod behavior;
mod dots;
mod files;
mod presets;
mod render;
mod shots;

struct Rig {
    _h: Harness<PatchCanvas>,
    ui: Ui,
    e: Editor,
    s: Arc<Shared>,
}

impl Rig {
    fn new() -> Self {
        let h = Harness::<PatchCanvas>::new(48000.0, 128);
        let s = h.instance().shared::<Shared>().unwrap();
        s.standalone
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let mut ui = Ui::for_tests::<PatchCanvas>(1280.0, 780.0);
        ui.attach_instance_for_tests(h.instance().clone());
        let e = Editor::with_theme(&ui, false);
        let mut rig = Self { _h: h, ui, e, s };
        rig.draw();
        rig
    }

    fn draw(&mut self) -> Screen {
        self.e.changed = true;
        let g = Grid::of(&self.ui);
        let mut scene = Screen::new(g.w, g.h);
        self.e.draw(&mut scene, &self.ui);
        scene
    }

    fn set(&mut self, p: Patch) {
        let text = p.to_text();
        self.s
            .document
            .from_state(
                &crate::patch::StateText {
                    patch: text.clone(),
                    baseline: text,
                    dirty: false,
                    file: None,
                }
                .encode(),
            )
            .unwrap();
        self.e.fitted = false;
        self.e.selected.clear();
        self.e.cable = None;
        self.draw();
    }

    fn pointer(&mut self, p: Point, phase: u8, m: Modifiers) {
        let (x, y) = (p.x as f64, p.y as f64);
        let event = match phase {
            0 => Input::Press {
                x,
                y,
                button: Button::Left,
                modifiers: m,
            },
            1 => Input::Move { x, y, modifiers: m },
            2 => Input::Release {
                x,
                y,
                button: Button::Left,
                modifiers: m,
            },
            _ => Input::DoubleClick {
                x,
                y,
                button: Button::Left,
                modifiers: m,
            },
        };
        self.e.input(&event, &self.ui);
        self.draw();
    }

    fn click(&mut self, p: Point, m: Modifiers) {
        self.pointer(p, 0, m);
        self.pointer(p, 2, m);
    }

    fn drag(&mut self, a: Point, b: Point, m: Modifiers) {
        self.pointer(a, 0, m);
        self.pointer(a.lerp(b, 0.5), 1, m);
        self.pointer(b, 1, m);
        self.pointer(b, 2, m);
    }

    fn key(&mut self, key: Key, m: Modifiers) {
        self.e.input(
            &Input::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers: m,
            },
            &self.ui,
        );
        self.draw();
    }

    fn pos(&self, id: &str) -> Point {
        let snap = self.s.document.snapshot();
        let m = snap.patch.module(id).unwrap();
        {
            let b = self.e.place(m);
            Point::new((b.x + b.r) as f32 / 2.0, (b.top + 2) as f32)
        }
    }

    fn port(&self, id: &str, output: bool, i: usize) -> Point {
        self.e
            .socket(
                &self.s.document.snapshot().patch,
                &Socket {
                    port: port(id, i),
                    output,
                },
            )
            .unwrap()
    }

    fn cell(&self, id: &str, i: usize) -> Point {
        let s = self.s.document.snapshot();
        let m = s.patch.module(id).unwrap();
        rect(self.e.place(m).cell(m.spec, i)).center()
    }

    fn action(&self, predicate: impl Fn(&Action) -> bool) -> Point {
        self.e
            .hits
            .iter()
            .find(|h| predicate(&h.action) && !h.rect.is_empty())
            .expect("visible action")
            .rect
            .center()
    }

    fn text(&mut self, text: &str) {
        for c in text.chars() {
            self.e.input(&Input::Char(c), &self.ui);
        }
        self.draw();
    }
}

fn port(id: &str, port: usize) -> Port {
    Port {
        module: id.into(),
        port,
    }
}

fn simple() -> Patch {
    let mut p = Patch {
        name: "test".into(),
        modules: vec![],
        cables: vec![],
    };
    p.add("oscillator", [0.0, 0.0]);
    p.add("filter", [300.0, 0.0]);
    p.add("scale", [300.0, 210.0]);
    p
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Default::default()
    }
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Default::default()
    }
}
