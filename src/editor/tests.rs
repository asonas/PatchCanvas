use super::*;
use crate::PatchCanvas;
use ferritron::testing::Harness;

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
        let e = Editor::new(&ui);
        let mut rig = Self { _h: h, ui, e, s };
        rig.draw();
        rig
    }

    fn draw(&mut self) -> Scene {
        let mut scene = Scene::new();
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
        self.e.screen(Point::new(m.at[0] + 15.0, m.at[1] + 12.0))
    }

    fn port(&self, id: &str, output: bool, i: usize) -> Point {
        self.e.screen(
            Editor::socket_at(
                &self.s.document.snapshot().patch,
                &Socket {
                    port: port(id, i),
                    output,
                },
            )
            .unwrap(),
        )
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

#[test]
fn node_and_multiple_drag_are_single_undo_steps() {
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    let a = r.pos("osc");
    let zoom = r.e.zoom;
    r.drag(a, a + Point::new(50.0, 35.0), Modifiers::default());
    let snap = r.s.document.snapshot();
    let m = snap.patch.module("osc").unwrap();
    assert!((m.at[0] - 50.0 / zoom).abs() < 0.01);
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, initial);
    assert!(!r.s.document.undo());
    r.draw();
    r.click(r.pos("osc"), Modifiers::default());
    r.click(r.pos("filter"), shift());
    assert_eq!(r.e.selected.len(), 2);
    let a = r.pos("filter");
    r.drag(a, a + Point::new(-30.0, 25.0), Modifiers::default());
    let after = r.s.document.snapshot();
    for id in ["osc", "filter"] {
        assert!(
            (after.patch.module(id).unwrap().at[0] - initial.module(id).unwrap().at[0]
                + 30.0 / zoom)
                .abs()
                < 0.01
        );
    }
    assert_eq!(after.patch.module("scale"), initial.module("scale"));
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, initial);
    assert!(!r.s.document.undo());
}

#[test]
fn cables_both_directions_rerouting_deleting_incompatible_and_escape() {
    let mut r = Rig::new();
    r.set(simple());
    let osc = r.port("osc", true, 0);
    let filter = r.port("filter", false, 0);
    let scale = r.port("scale", false, 0);
    r.drag(osc, filter, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch.cables,
        vec![Cable {
            from: port("osc", 0),
            to: port("filter", 0)
        }]
    );
    assert!(r.s.document.undo());
    assert!(!r.s.document.undo());
    r.draw();
    r.drag(filter, osc, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.cables.len(), 1);
    let baseline = r.s.document.snapshot().patch;
    r.pointer(filter, 0, Modifiers::default());
    r.pointer(scale, 1, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch,
        baseline,
        "preview does not mutate the document"
    );
    r.key(Key::Escape, Modifiers::default());
    r.pointer(scale, 2, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, baseline);
    r.drag(filter, scale, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.cables[0].to, port("scale", 0));
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, baseline);
    r.draw();
    let wrong = r.port("filter", true, 0);
    r.drag(osc, wrong, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, baseline);
    r.drag(filter, Point::new(850.0, 690.0), Modifiers::default());
    assert!(r.s.document.snapshot().patch.cables.is_empty());
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, baseline);
}

#[test]
fn cable_body_drop_snap_and_curve_selection() {
    let mut r = Rig::new();
    r.set(simple());
    let osc = r.port("osc", true, 0);
    let body = r.pos("filter");
    r.drag(osc, body, Modifiers::default());
    let c = r.s.document.snapshot().patch.cables[0].clone();
    assert_eq!(c.to, port("filter", 0));
    let (a, b) = paint::endpoints(&r.s.document.snapshot().patch, &c).unwrap();
    let mid = r.e.screen(bezier(curve(a, b), 0.5));
    r.click(mid, Modifiers::default());
    assert_eq!(r.e.cable, Some(c));
    r.key(Key::Delete, Modifiers::default());
    assert!(r.s.document.snapshot().patch.cables.is_empty());
    let target = r.port("filter", false, 0) + Point::new(-14.0, 0.0);
    r.drag(osc, target, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.cables.len(), 1);
}

#[test]
fn zoom_anchor_and_screen_space_socket_hits() {
    let mut r = Rig::new();
    r.set(simple());
    let at = Point::new(500.0, 400.0);
    let before = r.e.world(at);
    r.e.input(
        &Input::Wheel {
            x: at.x as f64,
            y: at.y as f64,
            delta: 3.0,
            delta_x: 0.0,
            modifiers: ctrl(),
        },
        &r.ui,
    );
    assert!((r.e.world(at) - before).length() < 0.001);
    r.e.zoom_at(at, 0.5);
    r.draw();
    let a = r.port("osc", true, 0) + Point::new(0.0, -8.0);
    let b = r.port("filter", false, 0) + Point::new(0.0, -8.0);
    r.drag(a, b, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.cables.len(), 1);
    r.key(Key::Character('0'), ctrl());
    assert_eq!(r.e.zoom, 1.0);
}

#[test]
fn values_drag_parse_reject_and_double_click_does_not_move() {
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    let m = initial.module("osc").unwrap();
    let point = r.e.screen(Point::new(
        m.at[0] + 160.0,
        m.at[1] + layout::param_y(1) - 4.0,
    ));
    r.drag(point, point + Point::new(0.0, -20.0), Modifiers::default());
    let after = r.s.document.snapshot().patch;
    assert!(after.same_structure(&initial));
    assert_ne!(after.module("osc").unwrap().values[1], m.values[1]);
    for module in &initial.modules {
        let edited = after.module(&module.id).unwrap();
        assert_eq!(module.at, edited.at);
        for i in 0..module.values.len() {
            if module.id != "osc" || i != 1 {
                assert_eq!(module.values[i], edited.values[i]);
            }
        }
    }
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, initial);
    assert!(!r.s.document.undo());
    r.draw();
    r.click(point, Modifiers::default());
    r.pointer(point, 3, Modifiers::default());
    r.pointer(point, 2, Modifiers::default());
    assert!(r.e.typing.is_some());
    r.text("1.2k");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch.module("osc").unwrap().values[1],
        1200.0
    );
    let before = r.s.document.snapshot().patch;
    r.pointer(point, 3, Modifiers::default());
    r.text("9999999");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
    assert!(r.e.notice.as_ref().unwrap().error);
    r.pointer(point, 3, Modifiers::default());
    r.text("440");
    r.key(Key::Escape, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
}

#[test]
fn list_click_and_drag_delete_duplicate_select_all() {
    let mut r = Rig::new();
    r.set(simple());
    let n = r.s.document.snapshot().patch.modules.len();
    let list = r.action(|a| matches!(a, Action::Add("noise")));
    r.click(list, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), n + 1);
    assert_eq!(r.e.selected.len(), 1);
    let list = r.action(|a| matches!(a, Action::Add("noise")));
    r.drag(list, Point::new(620.0, 620.0), Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), n + 2);
    r.key(Key::Character('D'), ctrl());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), n + 3);
    r.key(Key::Delete, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), n + 2);
    r.key(Key::Character('A'), ctrl());
    assert_eq!(r.e.selected.len(), n + 2);
    r.key(Key::Backspace, Modifiers::default());
    assert!(r.s.document.snapshot().patch.modules.is_empty());
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), n + 2);
}

#[test]
fn inspector_edit_rename_choices_slider_and_host_controls() {
    let mut r = Rig::new();
    r.set(simple());
    r.click(r.pos("filter"), Modifiers::default());
    let value = r.action(|a| matches!(a, Action::Value(_, 1)));
    r.click(value, Modifiers::default());
    r.text("1.2k");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(
        r.s.document
            .snapshot()
            .patch
            .module("filter")
            .unwrap()
            .values[1],
        1200.0
    );
    let value = r.action(|a| matches!(a, Action::Value(_, 1)));
    r.click(value, Modifiers::default());
    r.text("9999999");
    r.key(Key::Enter, Modifiers::default());
    let notice = r.e.notice.as_ref().unwrap();
    assert_eq!(
        notice.localized("en"),
        "Cutoff: 9999999 is out of range (20..20000 Hz)"
    );
    assert_eq!(
        notice.localized("ja"),
        "Cutoff: 9999999 は範囲外です（20〜20000 Hz）"
    );
    let id = r.action(|a| matches!(a, Action::Rename(_)));
    r.click(id, Modifiers::default());
    r.text("tone");
    r.key(Key::Enter, Modifiers::default());
    assert!(r.s.document.snapshot().patch.module("tone").is_some());
    assert_eq!(r.e.selected, ["tone"]);
    let choice = r.action(|a| matches!(a, Action::Choice(_, 0, 2)));
    r.click(choice, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch.module("tone").unwrap().values[0],
        2.0
    );
    let slider = r.action(|a| matches!(a, Action::Slider(_, 1, _)));
    r.pointer(slider, 3, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch.module("tone").unwrap().values[1],
        800.0
    );
    let run = r.action(|a| matches!(a, Action::Run));
    r.click(run, Modifiers::default());
    assert_eq!(r.ui.value("run"), 0.0);
    assert_eq!(r.e.next_frame(), None);
    let level = r.action(|a| matches!(a, Action::Host("level", _)));
    r.click(level, Modifiers::default());
    assert!((r.ui.normalized("level") - 0.5).abs() < 0.01);
}

#[test]
fn keyboard_capture_and_missing_instance() {
    let mut r = Rig::new();
    r.s.standalone
        .store(false, std::sync::atomic::Ordering::Relaxed);
    for key in [
        Key::Space,
        Key::Character('B'),
        Key::Character('S'),
        Key::Enter,
        Key::Tab,
        Key::Left,
    ] {
        assert!(!r.e.wants_key(key, Modifiers::default()), "{key:?}");
    }
    for key in [
        Key::Character('Z'),
        Key::Character('D'),
        Key::Character('A'),
        Key::Character('0'),
    ] {
        assert!(r.e.wants_key(key, ctrl()));
    }
    r.click(r.pos("filter"), Modifiers::default());
    let value = r.action(|a| matches!(a, Action::Value(_, 1)));
    r.click(value, Modifiers::default());
    assert!(r.e.wants_key(Key::Space, Modifiers::default()));
    assert!(!r.e.wants_key(Key::Character('Q'), ctrl()));
    r.key(Key::Escape, Modifiers::default());
    assert!(!r.e.wants_key(Key::Space, Modifiers::default()));
    let ui = Ui::for_tests::<PatchCanvas>(1280.0, 780.0);
    let mut editor = Editor::new(&ui);
    let mut s = Scene::new();
    editor.draw(&mut s, &ui);
    assert_eq!(s.len(), 1);
}

#[test]
fn font_weights_and_resize_fit() {
    let mut r = Rig::new();
    #[cfg(target_os = "macos")]
    {
        let normal = r.e.fonts.get(r.e.regular.0[0]).unwrap().clone();
        let bold = r.e.fonts.get(r.e.bold.0[0]).unwrap();
        assert!(bold.weight() >= 600, "{bold:?}");
        assert!(!bold.is_italic(), "{bold:?}");
        assert!(!normal.is_italic(), "{normal:?}");
    }
    r.ui.resize_for_tests(900.0, 560.0);
    r.e.fitted = false;
    r.draw();
    let patch = r.s.document.snapshot().patch;
    let [x, _, _, _] = layout::bounds(&patch).unwrap();
    assert!((r.e.screen(Point::new(x, 0.0)).x - Editor::canvas(&r.ui).x - 24.0).abs() < 0.01);
    r.key(Key::Character('F'), Modifiers::default());
    let [x, y, w, h] = layout::bounds(&patch).unwrap();
    let c = Editor::canvas(&r.ui);
    assert!(r.e.zoom < 0.6);
    assert!(r.e.screen(Point::new(x + w, y + h)).x <= c.right() - 23.0);
}

#[test]
fn double_click_and_unchanged_cancel_do_not_make_extra_edits() {
    let mut r = Rig::new();
    r.set(simple());
    r.s.document.edit(|p| p.set_value("osc", 1, 20000.0));
    r.draw();
    let before = r.s.document.snapshot().patch;
    let m = before.module("osc").unwrap();
    let value = r.e.screen(Point::new(
        m.at[0] + 160.0,
        m.at[1] + layout::param_y(1) - 4.0,
    ));
    r.pointer(value, 0, Modifiers::default());
    r.pointer(value + Point::new(0.0, -30.0), 1, Modifiers::default());
    r.key(Key::Escape, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
    let choice = r.e.screen(Point::new(
        m.at[0] + 160.0,
        m.at[1] + layout::param_y(0) - 4.0,
    ));
    let wave = m.values[0];
    r.click(choice, Modifiers::default());
    r.pointer(choice, 3, Modifiers::default());
    r.pointer(choice, 2, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch.module("osc").unwrap().values[0],
        (wave + 1.0) % 4.0
    );
    r.key(Key::Escape, Modifiers::default());
    r.click(r.pos("filter"), Modifiers::default());
    r.s.document.edit(|p| p.set_value("filter", 1, 1200.0));
    r.draw();
    let text = r.action(|a| matches!(a, Action::Value(_, 1)));
    r.click(text, Modifiers::default());
    r.pointer(text, 3, Modifiers::default());
    r.pointer(text, 2, Modifiers::default());
    assert_eq!(
        r.s.document
            .snapshot()
            .patch
            .module("filter")
            .unwrap()
            .values[1],
        800.0
    );
    assert!(r.e.typing.is_none());
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(
        r.s.document
            .snapshot()
            .patch
            .module("filter")
            .unwrap()
            .values[1],
        1200.0
    );
}

#[test]
fn dirty_new_requires_second_consecutive_press_and_preserves_file_on_cancel() {
    let mut r = Rig::new();
    r.s.document.edit(|p| p.name = "changed".into());
    r.draw();
    let new = r.action(|a| matches!(a, Action::New));
    r.click(new, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.name, "changed");
    assert_eq!(
        r.e.notice.as_ref().unwrap().text.ja,
        "もう一度押すと変更を捨てる"
    );
    r.click(new, Modifiers::default());
    assert!(r.s.document.snapshot().patch.modules.is_empty());
    assert!(r.s.document.snapshot().file.is_none());
    assert!(!r.s.document.snapshot().dirty);
}

#[test]
fn file_dialog_round_trips_without_windows() {
    let dir = std::env::temp_dir().join(format!("patch-editor-dialog-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = std::env::current_exe().unwrap();
    for mode in ["save", "save-as", "open", "cancel", "invalid", "changed"] {
        let path = dir.join(format!("{mode}.patch"));
        if ["open", "changed"].contains(&mode) {
            let mut p = simple();
            p.name = "from disk".into();
            std::fs::write(&path, p.to_text()).unwrap();
        }
        if mode == "invalid" {
            std::fs::write(&path, "name = [").unwrap();
        }
        let output = std::process::Command::new(&exe)
            .args(["--exact", "editor::tests::file_dialog_child", "--nocapture"])
            .env("PATCH_EDITOR_DIALOG_TEST", mode)
            .env("PATCH_EDITOR_DIALOG_PATH", &path)
            .env(
                "FERRITRON_GPU_DIALOG_ANSWER",
                if mode == "cancel" {
                    std::ffi::OsStr::new("cancel")
                } else {
                    path.as_os_str()
                },
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn file_dialog_child() {
    let Ok(mode) = std::env::var("PATCH_EDITOR_DIALOG_TEST") else {
        return;
    };
    assert!(std::env::var_os("FERRITRON_GPU_DIALOG_ANSWER").is_some());
    let path = std::path::PathBuf::from(std::env::var_os("PATCH_EDITOR_DIALOG_PATH").unwrap());
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    if mode == "save-as" {
        r.s.document
            .save_as(&path.with_extension("original.patch"))
            .unwrap();
    }
    if mode == "save" || mode == "save-as" {
        r.key(
            Key::Character('S'),
            Modifiers {
                ctrl: true,
                shift: mode == "save-as",
                alt: false,
            },
        );
    } else {
        r.s.document.edit(|p| p.name = "local edit".into());
        r.draw();
        r.key(Key::Character('O'), ctrl());
        assert!(r.e.request.is_none());
        if mode == "changed" {
            r.e.input(
                &Input::Key {
                    key: Key::Character('O'),
                    pressed: true,
                    repeat: false,
                    modifiers: ctrl(),
                },
                &r.ui,
            );
        } else {
            r.key(Key::Character('O'), ctrl());
        }
    }
    if mode == "changed" {
        r.s.document.edit(|p| p.name = "edit during dialog".into());
    }
    let until = Instant::now() + Duration::from_secs(5);
    while r.e.request.is_some() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
        r.draw();
    }
    assert!(r.e.request.is_none(), "dialog answered");
    match mode.as_str() {
        "save" | "save-as" => {
            assert_eq!(r.s.document.snapshot().file, Some(path.clone()));
            assert_eq!(
                *initial,
                Patch::parse(&std::fs::read_to_string(&path).unwrap()).unwrap()
            );
            assert!(!r.s.document.snapshot().dirty);
        }
        "open" => {
            assert_eq!(r.s.document.snapshot().patch.name, "from disk");
            assert_eq!(r.s.document.snapshot().file, Some(path));
            assert!(!r.s.document.snapshot().dirty);
        }
        "cancel" => {
            assert_eq!(r.s.document.snapshot().patch.name, "local edit");
            assert!(r.s.document.snapshot().file.is_none());
        }
        "invalid" => {
            assert_eq!(r.s.document.snapshot().patch.name, "local edit");
            assert!(r.e.notice.as_ref().unwrap().error);
        }
        "changed" => assert_eq!(r.s.document.snapshot().patch.name, "edit during dialog"),
        _ => unreachable!(),
    }
}

#[test]
fn disk_keep_and_reload_preserve_edits_and_undo() {
    let path = std::env::temp_dir().join(format!("patch-editor-disk-{}.patch", std::process::id()));
    let mut r = Rig::new();
    r.set(simple());
    r.s.document.save_as(&path).unwrap();
    r.s.document.edit(|p| p.name = "local edit".into());
    let mut external = simple();
    external.name = "external edit".into();
    std::fs::write(&path, external.to_text()).unwrap();
    r.s.document.poll_file();
    r.draw();
    assert!(r.s.document.snapshot().disk_changed);
    let keep = r.action(|a| matches!(a, Action::Keep));
    r.click(keep, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.name, "local edit");
    assert!(r.s.document.snapshot().disk_changed);
    assert!(
        !r.e.hits
            .iter()
            .any(|h| matches!(h.action, Action::Keep | Action::Reload))
    );
    external.name = "another external edit".into();
    std::fs::write(&path, external.to_text()).unwrap();
    r.s.document.poll_file();
    r.draw();
    let reload = r.action(|a| matches!(a, Action::Reload));
    r.click(reload, Modifiers::default());
    assert_eq!(*r.s.document.snapshot().patch, external);
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(r.s.document.snapshot().patch.name, "local edit");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn marquee_pan_cancel_and_idle_frames() {
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    let a = r.e.screen(Point::new(-12.0, -12.0));
    let b = r.e.screen(Point::new(490.0, 120.0));
    r.drag(a, b, shift());
    assert_eq!(r.e.selected.len(), 2);
    let pan = r.e.pan;
    let start = Point::new(750.0, 630.0);
    r.e.input(
        &Input::Press {
            x: start.x as f64,
            y: start.y as f64,
            button: Button::Middle,
            modifiers: Modifiers::default(),
        },
        &r.ui,
    );
    r.pointer(start + Point::new(30.0, -15.0), 1, Modifiers::default());
    r.e.input(
        &Input::Release {
            x: 780.0,
            y: 615.0,
            button: Button::Middle,
            modifiers: Modifiers::default(),
        },
        &r.ui,
    );
    assert_eq!(r.e.pan, pan + Point::new(30.0, -15.0));
    assert_eq!(r.s.document.snapshot().patch, initial);
    assert!(
        !r.s.document.redo(),
        "a cancelled gesture must not be redoable"
    );
    r.click(r.pos("osc"), ctrl());
    assert_eq!(r.e.selected, ["filter"]);
    let node = r.pos("filter");
    r.pointer(node, 0, Modifiers::default());
    r.pointer(node + Point::new(20.0, 20.0), 1, Modifiers::default());
    r.key(Key::Escape, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, initial);
    r.ui.edit("run", 0.0);
    r.draw();
    assert_eq!(r.e.next_frame(), None);
    let rev = r.e.revision.get();
    r.s.document.edit(|p| p.name = "outside editor".into());
    r.e.next_frame();
    r.draw();
    assert!(r.e.revision.get() > rev);
}

#[test]
fn cancelled_and_returned_gestures_preserve_history() {
    let mut r = Rig::new();
    r.set(simple());
    let d = &r.s.document;
    d.edit(|p| p.set_value("osc", 1, 440.0));
    d.edit(|p| p.set_value("osc", 1, 880.0));
    d.undo();
    let before = d.snapshot();
    d.begin_gesture();
    d.edit(|p| p.set_value("osc", 1, 900.0));
    d.cancel_gesture();
    assert_eq!(d.snapshot().patch, before.patch);
    assert!(d.redo());
    assert_eq!(d.snapshot().patch.module("osc").unwrap().values[1], 880.0);
    d.begin_gesture();
    d.edit(|p| p.set_value("osc", 1, 1200.0));
    d.edit(|p| p.set_value("osc", 1, 880.0));
    d.end_gesture();
    assert!(d.undo());
    assert_eq!(d.snapshot().patch.module("osc").unwrap().values[1], 440.0);
    assert!(d.undo());
    assert_eq!(d.snapshot().patch.module("osc").unwrap().values[1], 220.0);
    assert!(!d.undo());
    for i in 0..205 {
        d.edit(|p| p.name = format!("edit-{i}"));
    }
    d.begin_gesture();
    d.edit(|p| p.name = "cancelled".into());
    d.cancel_gesture();
    d.begin_gesture();
    d.edit(|p| p.name = "temporary".into());
    d.edit(|p| p.name = "edit-204".into());
    d.end_gesture();
    let mut count = 0;
    while d.undo() {
        count += 1;
    }
    assert_eq!(count, 200);
}

#[test]
fn editor_observes_revision_without_restoring_or_polling_files() {
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    };
    let mut r = Rig::new();
    let link = Arc::new(crate::engine::Link::new());
    let s = Arc::new(Shared {
        document: crate::document::Document::new(link.clone()),
        link,
        meters: crate::Meters::default(),
        standalone: AtomicBool::new(false),
        restore: Mutex::new(()),
        restored: Arc::new(AtomicU64::new(u64::MAX)),
        argument: Mutex::new(None),
        argument_opened: AtomicBool::new(false),
    });
    r.ui.instance().unwrap().attach(s.clone());
    let path =
        std::env::temp_dir().join(format!("patch-editor-observe-{}.patch", std::process::id()));
    s.document.save_as(&path).unwrap();
    let before = s.document.snapshot();
    let mut patch = simple();
    patch.name = "external file".into();
    std::fs::write(&path, patch.to_text()).unwrap();
    std::thread::sleep(Duration::from_millis(110));
    r.e.refresh(&r.ui);
    r.e.next_frame();
    assert_eq!(s.document.revision(), before.revision);
    assert_eq!(s.restored.load(Ordering::Acquire), u64::MAX);
    s.document.poll_file();
    r.e.refresh(&r.ui);
    assert_eq!(r.e.snapshot.as_ref().unwrap().patch.name, "external file");
    assert_eq!(r.e.revision.get(), s.document.revision());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn wheel_uses_platform_points_in_canvas_and_both_panels() {
    let mut r = Rig::new();
    let expected = if cfg!(target_os = "macos") {
        10.0
    } else {
        40.0
    };
    let pan = r.e.pan;
    let mut wheel = |at: Point| {
        r.e.input(
            &Input::Wheel {
                x: at.x as f64,
                y: at.y as f64,
                delta: -1.0,
                delta_x: 2.0,
                modifiers: Modifiers::default(),
            },
            &r.ui,
        );
    };
    wheel(Editor::canvas(&r.ui).center());
    assert_eq!(r.e.pan, pan + Point::new(2.0 * expected, -expected));
    r.e.left_height = 2000.0;
    r.e.right_height = 2000.0;
    for x in [50.0, 1200.0] {
        r.e.input(
            &Input::Wheel {
                x,
                y: 200.0,
                delta: -1.0,
                delta_x: 0.0,
                modifiers: Modifiers::default(),
            },
            &r.ui,
        );
    }
    assert_eq!(r.e.left_scroll, expected);
    assert_eq!(r.e.right_scroll, expected);
}

#[test]
fn meter_attacks_immediately_and_releases_40_db_per_second() {
    use super::paint::meter_release;
    assert_eq!(meter_release(0.0, 0.8, 0.01), 0.8);
    assert!((meter_release(1.0, 0.0, 1.0) - 0.01).abs() < 1e-6);
    let mut value = 1.0;
    for _ in 0..30 {
        value = meter_release(value, 0.0, 1.0 / 30.0);
    }
    assert!((value - 0.01).abs() < 1e-6);
    assert_eq!(meter_release(1.0, 0.5, 1.0), 0.5);
    let mut r = Rig::new();
    r.e.bars = [1.0; 2];
    r.e.meter_time = Instant::now() - Duration::from_millis(500);
    r.draw();
    for bar in r.e.bars {
        assert!((0.05..0.11).contains(&bar));
    }
}

#[test]
fn level_has_units_and_zoom_text_is_centered() {
    assert_eq!(super::paint::level_label(-6.0), "-6 dB");
    assert_eq!(super::paint::level_label(-0.1), "0 dB");
    assert_eq!(super::paint::level_label(-0.5), "0 dB");
    assert_eq!(super::paint::level_label(2.5), "2 dB");
    let mut r = Rig::new();
    for label in ["25%", "77%", "100%", "300%"] {
        let layout =
            r.e.fonts
                .layout(label, &TextStyle::new(r.e.regular.clone(), 10.0));
        let rect = Rect::new(600.0, 700.0, 38.0, 24.0);
        let at = super::paint::centered_text(rect, &layout);
        assert!((at.x + layout.width() * 0.5 - rect.center().x).abs() < 0.001);
        assert!((at.y + layout.height() * 0.5 - rect.center().y).abs() < 0.001);
    }
}

#[test]
fn hover_cursors_distinguish_values_ports_nodes_background_and_buttons() {
    let mut r = Rig::new();
    r.set(simple());
    for (at, expected) in [
        (r.pos("osc"), Cursor::Arrow),
        (r.port("osc", true, 0), Cursor::Crosshair),
        (Point::new(800.0, 700.0), Cursor::Grab),
        (r.action(|a| matches!(a, Action::New)), Cursor::Hand),
        (
            r.action(|a| matches!(a, Action::Host("level", _))),
            Cursor::ResizeVertical,
        ),
    ] {
        r.pointer(at, 1, Modifiers::default());
        assert_eq!(r.ui.cursor(), expected);
    }
    let module = r.s.document.snapshot().patch.module("osc").unwrap().clone();
    let at = r.e.screen(Point::new(
        module.at[0] + 160.0,
        module.at[1] + layout::param_y(1),
    ));
    r.pointer(at, 1, Modifiers::default());
    assert_eq!(r.ui.cursor(), Cursor::ResizeVertical);
    r.click(r.pos("filter"), Modifiers::default());
    for at in [
        r.action(|a| matches!(a, Action::Slider(..))),
        r.action(|a| matches!(a, Action::Value(..))),
    ] {
        r.pointer(at, 1, Modifiers::default());
        assert_eq!(r.ui.cursor(), Cursor::ResizeVertical);
    }
}

#[test]
fn duplicate_kind_badges_only_appear_for_shared_kinds_and_fit() {
    let mut r = Rig::new();
    let mut p = simple();
    assert!(r.e.module_badge(&p, p.module("osc").unwrap()).is_none());
    let id = p.add("oscillator", [240.0, 160.0]);
    p.rename(&id, "oscillator_with_a_very_long_identifier")
        .unwrap();
    assert_eq!(
        r.e.module_badge(&p, p.module("osc").unwrap()).as_deref(),
        Some("osc")
    );
    let module = p.module("oscillator_with_a_very_long_identifier").unwrap();
    let badge = r.e.module_badge(&p, module).unwrap();
    assert!(badge.ends_with('…'));
    let title =
        r.e.fonts
            .layout(module.spec.title, &TextStyle::new(r.e.bold.clone(), 12.0));
    let label =
        r.e.fonts
            .layout(&badge, &TextStyle::new(r.e.regular.clone(), 10.0));
    assert!(title.width() + label.width() + 30.0 <= layout::WIDTH);
    assert!(r.e.module_badge(&p, p.module("filter").unwrap()).is_none());
}

#[test]
fn standalone_detection_and_host_safe_shortcuts() {
    use std::{path::Path, sync::atomic::Ordering};
    assert!(crate::is_standalone(Some(Path::new(
        "/Applications/Patch Canvas.app/Contents/MacOS/Patch Canvas"
    ))));
    assert!(crate::is_standalone(Some(Path::new(
        "C:/Apps/Patch Canvas.exe"
    ))));
    for path in [
        None,
        Some(Path::new("/Applications/DAW")),
        Some(Path::new("Patch Canvas Helper")),
    ] {
        assert!(!crate::is_standalone(path));
    }
    let mut r = Rig::new();
    for standalone in [false, true] {
        r.s.standalone.store(standalone, Ordering::Relaxed);
        for key in [Key::Character('S'), Key::Character('O')] {
            assert_eq!(r.e.wants_key(key, ctrl()), standalone);
            if !standalone {
                assert!(!r.e.input(
                    &Input::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers: ctrl()
                    },
                    &r.ui
                ));
                assert!(r.e.request.is_none());
            }
        }
        assert_eq!(r.e.wants_key(Key::Space, Modifiers::default()), standalone);
        let run = r.ui.value("run");
        r.key(Key::Space, Modifiers::default());
        assert_eq!(r.ui.value("run"), if standalone { 1.0 - run } else { run });
        let help = r.e.controls(&r.ui).join("\n");
        assert_eq!(help.contains("Space"), standalone);
        assert_eq!(help.contains("Cmd/Ctrl+S"), standalone);
        assert_eq!(help.contains("Cmd/Ctrl+O"), standalone);
    }
}

#[test]
fn bilingual_notices_and_patch_errors_keep_line_and_reason() {
    let mut r = Rig::new();
    r.s.document.edit(|p| p.name = "changed".into());
    r.draw();
    r.click(r.action(|a| matches!(a, Action::New)), Modifiers::default());
    let notice = r.e.notice.as_ref().unwrap();
    assert_eq!(notice.localized("en"), "Press again to discard changes.");
    assert_eq!(notice.localized("ja-JP"), "もう一度押すと変更を捨てる");
    for (body, line, ja) in [
        ("name = [", 1, "TOML"),
        ("name='x'\n[modules.osc]\ntype='missing'", 3, "不明な種類"),
        (
            "name='x'\n[modules.osc]\ntype='oscillator'\nfrequency=-1",
            4,
            "範囲外",
        ),
        (
            "name='x'\n[modules.osc]\ntype='oscillator'\nwrong=1",
            4,
            "不明な項目",
        ),
        (
            "name='x'\ncables=['missing.out -> missing.in']",
            2,
            "不明なモジュール",
        ),
        ("name='x'\n[modules.osc]\nfrequency=1", 2, "不明な種類"),
    ] {
        let error = Patch::parse(body).unwrap_err();
        let notice = Notice::error(error.into());
        assert!(
            notice.text.en.starts_with(&format!("line {line}:")),
            "{}",
            notice.text
        );
        assert!(
            notice.text.ja.starts_with(&format!("{line} 行目:")),
            "{}",
            notice.text.ja
        );
        assert!(notice.text.ja.contains(ja), "{}", notice.text.ja);
    }
    let path = std::env::temp_dir().join(format!("patch-bilingual-{}.patch", std::process::id()));
    r.s.document.save_as(&path).unwrap();
    r.s.document.edit(|p| p.name = "local".into());
    std::fs::write(&path, "name='external'").unwrap();
    r.s.document.poll_file();
    let n = r.s.document.snapshot().notice.unwrap();
    assert!(n.text.en.contains("File changed"));
    assert!(n.text.ja.contains("外部で変更"));
    std::fs::write(&path, "name=[").unwrap();
    r.s.document.poll_file();
    r.s.document.poll_file();
    let n = r.s.document.snapshot().notice.unwrap();
    assert!(n.text.en.starts_with("line 1:"));
    assert!(n.text.ja.starts_with("1 行目:"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn gpu_matches_cpu_editor_retina() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        {
            Ok(adapter) => adapter,
            Err(reason) => {
                eprintln!("skipped GPU editor comparison: {reason}");
                return;
            }
        };
    let (device, queue) =
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) {
            Ok(pair) => pair,
            Err(reason) => {
                eprintln!("skipped GPU editor comparison: device unavailable: {reason}");
                return;
            }
        };
    // common.rs in ferritron-gpu-view uses this format for the macOS window.
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = Renderer::new(&device, format);
    let mut r = Rig::new();
    r.set(Patch::parse(include_str!("../../patches/echo_pluck.patch")).unwrap());
    let size = (2560, 1560);
    for busy in [false, true] {
        if busy {
            let mut p = simple();
            p.add("oscillator", [0.0, 180.0]);
            p.connect(port("filter", 0), port("scale", 0)).unwrap();
            p.connect(port("scale", 0), port("filter", 0)).unwrap();
            r.set(p);
            assert!(r.e.feedback.iter().any(|&feedback| feedback));
            r.e.selected = vec!["filter".into()];
            r.draw();
            let value = r.action(|a| matches!(a, Action::Value(_, 1)));
            r.click(value, Modifiers::default());
            r.text("1.2k");
            assert!(r.e.typing.is_some());
            r.e.drag = Some(Drag::Cable {
                fixed: Socket {
                    port: port("osc", 0),
                    output: true,
                },
                removed: None,
            });
            r.e.pointer = Point::new(720.0, 250.0);
        }
        let name = if busy { "14-gpu-busy" } else { "13-gpu" };
        let scene = r.draw();
        let cpu = CpuRenderer::new().render(&scene, size, 2.0);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(name),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        renderer.render(
            &device,
            &queue,
            &mut encoder,
            &view,
            &scene,
            RenderOptions::new(size).with_scale(2.0),
        );
        queue.submit([encoder.finish()]);
        // This helper removes row padding and swaps BGRA to RGBA (gpu.rs).
        let mut data = gpu::read_texture_rgba8(&device, &queue, &texture, size);
        for pixel in data.as_chunks_mut::<4>().0 {
            let alpha = pixel[3] as f32 / 255.0;
            if alpha > 0.0 {
                for channel in &mut pixel[..3] {
                    *channel = ((*channel as f32 / alpha).clamp(0.0, 255.0) + 0.5) as u8;
                }
            }
        }
        let image = RgbaImage {
            width: size.0,
            height: size.1,
            data,
        };
        if let Some(dir) = std::env::var_os("PATCH_CANVAS_SHOTS") {
            let mut dir = std::path::PathBuf::from(dir);
            if r.ui.language().starts_with("ja") {
                dir = dir.join("ja");
            }
            std::fs::create_dir_all(&dir).unwrap();
            image.save_png(dir.join(format!("{name}.png"))).unwrap();
        }
        assert_eq!(image.data.len(), cpu.data.len());
        let max = image
            .data
            .iter()
            .zip(&cpu.data)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        let mean = image
            .data
            .iter()
            .zip(&cpu.data)
            .map(|(a, b)| a.abs_diff(*b) as f64)
            .sum::<f64>()
            / image.data.len() as f64;
        let bad = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .zip(cpu.data.as_chunks::<4>().0)
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 48))
            .count();
        eprintln!(
            "{name}: {:?}: max {max}, mean {mean:.6}, pixels over 48: {bad}",
            adapter.get_info()
        );
        // gpu_match.rs starts at mean 0.3 / 40 bad pixels for Retina shapes
        // (text: 0.3 / 20). Apple M3 Metal measured 0.003006 / 0 for
        // echo_pluck and 0.000770 / 0 for busy; keep the absolute bad-pixel
        // cap rather than scaling it with this much larger image.
        // Removing only the GPU's active cable was checked locally: mean
        // 0.102271, 3532 bad pixels, and this assertion failed.
        assert!(
            mean <= 0.01 && bad <= 40,
            "{name}: mean {mean:.6}, bad {bad}"
        );
    }
}

#[test]
fn png_scenarios() {
    let Some(dir) = std::env::var_os("PATCH_CANVAS_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let mut r = Rig::new();
    let dir = if r.ui.language().starts_with("ja") {
        dir.join("ja")
    } else {
        dir
    };
    std::fs::create_dir_all(&dir).unwrap();
    fn shot(r: &mut Rig, dir: &std::path::Path, name: &str) {
        r.s.meters.push(0.11, 0.08);
        r.s.meters.set_load(0.07);
        let scene = r.draw();
        let image = CpuRenderer::new().render(
            &scene,
            ((r.ui.width() * 2.0) as u32, (r.ui.height() * 2.0) as u32),
            2.0,
        );
        image.save_png(dir.join(format!("{name}.png"))).unwrap();
        assert_eq!(image.pixel(0, 0), [0x14, 0x17, 0x19, 255]);
    }
    shot(&mut r, &dir, "01-initial");
    r.e.zoom_at(Editor::canvas(&r.ui).center(), 1.0);
    r.e.pan.x = Editor::canvas(&r.ui).x + 24.0;
    shot(&mut r, &dir, "02-100-percent");
    r.e.zoom_at(Editor::canvas(&r.ui).center(), 0.77);
    r.e.pan.x = Editor::canvas(&r.ui).x + 24.0;
    shot(&mut r, &dir, "03-77-percent");
    r.e.selected = vec!["filter".into()];
    r.e.last_selected = Some("filter".into());
    shot(&mut r, &dir, "04-filter");
    r.e.selected = vec!["osc".into(), "clock".into(), "filter".into()];
    shot(&mut r, &dir, "05-three-selected");
    r.e.drag = Some(Drag::Cable {
        fixed: Socket {
            port: port("osc", 0),
            output: true,
        },
        removed: None,
    });
    r.e.pointer = Point::new(720.0, 250.0);
    shot(&mut r, &dir, "06-cable");
    r.e.drag = None;
    r.e.selected = vec!["filter".into()];
    r.draw();
    let value = r.action(|a| matches!(a, Action::Value(_, 1)));
    r.click(value, Modifiers::default());
    r.text("1.2k");
    shot(&mut r, &dir, "07-typing");
    r.key(Key::Escape, Modifiers::default());
    r.e.notice = Some(Notice::error(
        crate::message::parse_value(
            &crate::catalogue::spec("filter").unwrap().params[1],
            "9999999",
            "Cutoff",
        )
        .unwrap_err(),
    ));
    shot(&mut r, &dir, "08-error");
    r.e.notice = None;
    let mut p = simple();
    p.connect(port("filter", 0), port("scale", 0)).unwrap();
    p.connect(port("scale", 0), port("filter", 0)).unwrap();
    r.set(p);
    shot(&mut r, &dir, "09-feedback");
    r.ui.resize_for_tests(900.0, 560.0);
    r.e.fitted = false;
    r.draw();
    shot(&mut r, &dir, "10-narrow");
    r.ui.resize_for_tests(1280.0, 780.0);
    r.e.fitted = false;
    r.e.last_selected = Some("filter".into());
    r.e.pointer = r.pos("filter");
    r.draw();
    let name = if r.ui.language().starts_with("ja") {
        "11-japanese-help"
    } else {
        "11-english-help"
    };
    shot(&mut r, &dir, name);
    let mut p = simple();
    p.add("oscillator", [0.0, 160.0]);
    r.set(p);
    shot(&mut r, &dir, "12-duplicate-kind");
}
