use super::*;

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
    assert!((m.at[0] - (50.0 * 2.0 / zoom / 2.0).round() * 2.0).abs() < 0.01);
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
                + 60.0 / zoom)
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
    assert!(!r.e.cable_visible(&baseline.cables[0]));
    r.pointer(scale, 1, Modifiers::default());
    assert_eq!(
        r.s.document.snapshot().patch,
        baseline,
        "preview does not mutate the document"
    );
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.cable_visible(&baseline.cables[0]));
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
    r.drag(filter, Point::new(600.0, 320.0), Modifiers::default());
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
    let (a, b) = r.e.endpoints(&r.s.document.snapshot().patch, &c).unwrap();
    let route = crate::look::paint::route(
        (a.x as i32, a.y as i32),
        (b.x as i32, b.y as i32),
        r.e.zoom as f64,
    );
    let q = route.dots[route.dots.len() / 2];
    let mid = Point::new(q.0 as f32, q.1 as f32);
    r.click(mid, Modifiers::default());
    assert_eq!(r.e.cable, Some(c));
    r.key(Key::Delete, Modifiers::default());
    assert!(r.s.document.snapshot().patch.cables.is_empty());
    let target = r.port("filter", false, 0) + Point::new(-5.0, 0.0);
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
    let a = r.port("osc", true, 0) + Point::new(0.0, -5.0);
    let b = r.port("filter", false, 0) + Point::new(0.0, -5.0);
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
    let point = r.cell("osc", 1);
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
    assert!(r.e.notice.as_ref().unwrap().icon.is_some());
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
    r.drag(list, Point::new(430.0, 300.0), Modifiers::default());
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
    let value = r.cell("filter", 1);
    r.pointer(value, 3, Modifiers::default());
    assert!(r.e.wants_key(Key::Space, Modifiers::default()));
    assert!(!r.e.wants_key(Key::Character('Q'), ctrl()));
    r.key(Key::Escape, Modifiers::default());
    assert!(!r.e.wants_key(Key::Space, Modifiers::default()));
    let ui = Ui::for_tests::<PatchCanvas>(1280.0, 780.0);
    let mut editor = Editor::new(&ui);
    let mut s = Screen::new(640, 390);
    editor.draw(&mut s, &ui);
    assert!(s.dots.iter().all(|&v| v == crate::look::palette::FLOOR));
}

#[test]
fn marquee_pan_cancel_and_idle_frames() {
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    let a = r.e.screen(Point::new(-12.0, -12.0));
    let b = r.e.screen(Point::new(225.0, 70.0));
    r.drag(a, b, shift());
    assert_eq!(r.e.selected.len(), 2);
    let pan = r.e.pan;
    let start = Point::new(540.0, 310.0);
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
            x: 570.0,
            y: 295.0,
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
    r.e.frame_time = Some(r.e.meter_time + Duration::from_millis(500));
    r.draw();
    for bar in r.e.bars {
        assert!((0.05..0.11).contains(&bar));
    }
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
    }
}
