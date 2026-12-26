use super::*;
use crate::look::paint::HeaderKey;

#[test]
fn rename_choices_bubbles_and_host_controls() {
    let mut r = Rig::new();
    r.set(simple());
    r.click(r.pos("filter"), Modifiers::default());
    let a = r.cell("filter", 1);
    r.pointer(a, 3, Modifiers::default());
    assert!(r.e.typing.as_ref().unwrap().rect.y > a.y);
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
    r.pointer(a, 3, Modifiers::default());
    r.text("9999999");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(
        r.e.notice.as_ref().unwrap().localized("en"),
        "Cutoff: 9999999 is out of range (20..20000 Hz)"
    );
    assert_eq!(
        r.e.notice.as_ref().unwrap().localized("ja"),
        "Cutoff: 9999999 は範囲外です（20〜20000 Hz）"
    );
    let name = r.action(|a| matches!(a, Action::Rename(_)));
    r.click(name, Modifiers::default());
    r.text("tone");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(r.e.selected, ["tone"]);
    r.click(r.cell("tone", 0), Modifiers::default());
    assert_eq!(r.e.choices, Some(("tone".into(), 0)));
    let choice = r.action(|a| matches!(a, Action::Choice(_, 0, 2)));
    r.click(choice, Modifiers::default());
    assert!(r.e.choices.is_none());
    assert_eq!(
        r.s.document.snapshot().patch.module("tone").unwrap().values[0],
        2.0
    );
    r.click(r.cell("tone", 0), Modifiers::default());
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.choices.is_none());
    r.click(r.cell("tone", 0), Modifiers::default());
    r.click(Point::new(610.0, 290.0), Modifiers::default());
    assert!(r.e.choices.is_none());
    let run = r.action(|a| matches!(a, Action::Run));
    r.click(run, Modifiers::default());
    assert_eq!(r.ui.value("run"), 0.0);
    assert_eq!(r.e.next_frame(), None);
    let level = r.action(|a| matches!(a, Action::Host("level", _)));
    r.click(level, Modifiers::default());
    assert!((r.ui.normalized("level") - 0.5).abs() < 0.01);
}

#[test]
fn double_click_and_cancel_keep_history() {
    let mut r = Rig::new();
    r.set(simple());
    let before = r.s.document.snapshot().patch;
    let a = r.cell("osc", 1);
    r.pointer(a, 0, Modifiers::default());
    r.pointer(a + Point::new(10.0, -10.0), 1, Modifiers::default());
    r.key(Key::Escape, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
    assert!(!r.s.document.undo());
    assert!(!r.s.document.redo());
    r.click(a, Modifiers::default());
    r.pointer(a, 3, Modifiers::default());
    r.pointer(a, 2, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
    assert!(r.e.typing.is_some());
    r.text("440");
    r.key(Key::Enter, Modifiers::default());
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, before);
    assert!(!r.s.document.undo());
}

#[test]
fn relative_values_shift_and_sequencer_gaps() {
    let mut r = Rig::new();
    r.set(simple());
    let a = r.cell("osc", 1);
    let before = r.s.document.snapshot().patch.module("osc").unwrap().values[1];
    r.drag(a, a + Point::new(10.0, 0.0), Modifiers::default());
    let normal = r.s.document.snapshot().patch.module("osc").unwrap().values[1];
    r.s.document.undo();
    r.draw();
    r.drag(a, a + Point::new(10.0, 0.0), shift());
    let fine = r.s.document.snapshot().patch.module("osc").unwrap().values[1];
    assert!(fine > before && fine < normal);
    let mut patch = simple();
    let id = patch.add("sequencer", [0.0, 200.0]);
    r.set(patch);
    let b =
        r.e.place(r.s.document.snapshot().patch.module(&id).unwrap());
    let spec = crate::catalogue::spec("sequencer").unwrap();
    let c = b.cell(spec, 2);
    let gap = Point::new((c.x + c.w) as f32, (c.y + c.h / 2) as f32);
    assert_eq!(
        r.e.param_hit(r.s.document.snapshot().patch.module(&id).unwrap(), gap),
        Some(2)
    );
    let before = r.s.document.snapshot().patch;
    r.drag(gap, gap + Point::new(20.0, 0.0), Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch, before);
    r.drag(gap, gap + Point::new(0.0, -10.0), Modifiers::default());
    assert_ne!(r.s.document.snapshot().patch, before);
    assert!(r.s.document.undo());
    assert_eq!(r.s.document.snapshot().patch, before);
}

#[test]
fn macros_are_relative_and_bracket_host_edits() {
    let mut r = Rig::new();
    for i in 0..8 {
        let key = HOST_KEYS[i + 2];
        r.ui.edit(key, 0.3);
        r.draw();
        let a = r.action(|a| matches!(a,Action::Host(k,_) if *k==key));
        r.click(a, Modifiers::default());
        assert!((r.ui.value(key) - 0.3).abs() < 1e-6);
        r.drag(a, a + Point::new(20.0, -10.0), Modifiers::default());
        assert!((r.ui.value(key) - 0.6).abs() < 1e-6);
        r.pointer(a, 0, Modifiers::default());
        r.key(Key::Escape, Modifiers::default());
        assert!(r.e.drag.is_none());
    }
}

#[test]
fn place_centres_hit_at_every_zoom() {
    let mut r = Rig::new();
    for zoom in [0.25, 0.5, 1.0, 2.0, 3.0] {
        for spec in CATALOGUE {
            let mut patch = Patch {
                name: "test".into(),
                modules: vec![],
                cables: vec![],
            };
            let id = patch.add(spec.kind, [0.0, 0.0]);
            r.set(patch);
            r.e.zoom = zoom;
            r.e.pan = Point::new(130.0, 60.0);
            r.draw();
            let patch = r.s.document.snapshot().patch;
            let m = patch.module(&id).unwrap();
            for output in [false, true] {
                let ports = if output { spec.outputs } else { spec.inputs };
                for i in 0..ports.len() {
                    let a = r.port(&id, output, i);
                    assert_eq!(
                        r.e.port_hit(&patch, a, r.e.port_radius(), None),
                        Some(Socket {
                            port: port(&id, i),
                            output
                        }),
                        "{} {zoom}",
                        spec.kind
                    );
                    r.pointer(a, 0, Modifiers::default());
                    assert!(
                        matches!(&r.e.drag,Some(Drag::Cable {fixed,..}) if fixed.port==port(&id,i))
                    );
                    r.key(Key::Escape, Modifiers::default());
                }
            }
            for i in 0..spec.params.len() {
                let a = r.cell(&id, i);
                let cell = r.e.place(m).cell(spec, i);
                if cell.w == 0 {
                    continue;
                }
                if zoom < 0.4 {
                    assert_eq!(r.e.param_hit(m, a), None);
                    continue;
                }
                assert_eq!(r.e.param_hit(m, a), Some(i), "{} {i} {zoom}", spec.kind);
                r.pointer(a, 0, Modifiers::default());
                assert!(
                    matches!(&r.e.drag,Some(Drag::Value {param,..}) if *param==i)
                        || r.e.choices == Some((id.clone(), i))
                );
                r.key(Key::Escape, Modifiers::default());
            }
        }
    }
}

#[test]
fn chrome_fits_small_and_large_windows() {
    let mut r = Rig::new();
    for (w, h) in [(900.0, 560.0), (2600.0, 1700.0)] {
        r.ui.resize_for_tests(w, h);
        r.draw();
        let top: Vec<_> = r.e.hits.iter().filter(|h| h.rect.y < TOP as f32).collect();
        for (i, a) in top.iter().enumerate() {
            assert!(a.rect.x >= 0.0 && a.rect.right() <= w as f32 / 2.0);
            for b in &top[i + 1..] {
                assert!(a.rect.intersect(&b.rect).is_empty());
            }
        }
        let shelf: Vec<_> =
            r.e.hits
                .iter()
                .filter(|h| matches!(h.action, Action::Add(_)))
                .collect();
        assert_eq!(shelf.len(), 16);
        for a in shelf {
            assert!(a.rect.bottom() <= h as f32 / 2.0 && a.rect.y >= TOP as f32);
        }
    }
}

#[test]
fn arrange_copy_delete_and_plug_are_single_undo_steps() {
    let mut r = Rig::new();
    r.set(simple());
    let initial = r.s.document.snapshot().patch;
    r.key(Key::Character('L'), Modifiers::default());
    assert_ne!(r.s.document.snapshot().patch, initial);
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(r.s.document.snapshot().patch, initial);
    assert!(!r.s.document.undo());
    r.click(r.pos("osc"), Modifiers::default());
    let copy = r.action(|a| matches!(a, Action::Duplicate));
    r.click(copy, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), 4);
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(r.s.document.snapshot().patch, initial);
    r.click(r.pos("filter"), Modifiers::default());
    let bin = r.action(|a| matches!(a, Action::Delete));
    r.click(bin, Modifiers::default());
    assert!(r.s.document.snapshot().patch.module("filter").is_none());
    r.key(Key::Character('Z'), ctrl());
    r.drag(
        r.port("osc", true, 0),
        r.port("filter", false, 0),
        Modifiers::default(),
    );
    let cable = r.s.document.snapshot().patch.cables[0].clone();
    r.e.cable = Some(cable.clone());
    r.draw();
    let plug = r.action(|a| matches!(a, Action::Disconnect(_)));
    r.click(plug, Modifiers::default());
    assert!(r.s.document.snapshot().patch.cables.is_empty());
    r.key(Key::Character('Z'), ctrl());
    assert_eq!(r.s.document.snapshot().patch.cables, [cable]);
}

#[test]
fn sheet_is_modal_and_layout_uses_standalone_keys() {
    let mut r = Rig::new();
    r.set(simple());
    r.ui.resize_for_tests(900.0, 560.0);
    r.draw();
    assert!(!r.e.hits.iter().any(|h| matches!(h.action, Action::Arrange)));
    let help = r.action(|a| matches!(a, Action::Help));
    r.click(help, Modifiers::default());
    assert!(r.e.sheet);
    assert!(r.e.wants_key(Key::Space, Modifiers::default()));
    let before = r.s.document.snapshot().patch;
    r.key(Key::Delete, Modifiers::default());
    assert!(r.e.sheet);
    assert_eq!(r.s.document.snapshot().patch, before);
    r.key(Key::Escape, Modifiers::default());
    r.key(Key::Character('L'), Modifiers::default());
    assert_ne!(r.s.document.snapshot().patch, before);
    r.click(help, Modifiers::default());
    r.key(Key::Escape, Modifiers::default());
    assert!(!r.e.sheet);
}

#[test]
fn notices_wrap_dismiss_and_reappear_for_new_errors() {
    let mut r = Rig::new();
    r.e.notice = Some(Notice::error(crate::message::Message::new(
        "a very long error ".repeat(80),
        "長い間違い".repeat(80),
    )));
    r.draw();
    let close = r.action(|a| matches!(a, Action::Dismiss));
    r.click(close, Modifiers::default());
    r.draw();
    assert!(!r.e.hits.iter().any(|h| matches!(h.action, Action::Dismiss)));
    r.e.notice = Some(Notice::error(crate::message::Message::new(
        "another error",
        "別の間違い",
    )));
    r.draw();
    assert!(r.e.hits.iter().any(|h| matches!(h.action, Action::Dismiss)));
    let lines = super::super::status::wrap(&"word ".repeat(100), 70);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| crate::look::art::width(l) <= 70));
}

#[test]
fn empty_screen_and_unchanged_frames() {
    let mut r = Rig::new();
    r.set(Patch {
        name: "empty".into(),
        modules: vec![],
        cables: vec![],
    });
    assert_eq!(r.e.zoom, 1.0);
    let mut screen = r.draw();
    let before = screen.clone();
    r.e.changed = false;
    r.e.draw(&mut screen, &r.ui);
    assert_eq!(screen, before);
    screen.dots.fill(73);
    r.e.draw(&mut screen, &r.ui);
    assert!(
        screen.dots.iter().all(|&v| v == 73),
        "unchanged frame is retained"
    );
    r.e.input(
        &Input::Move {
            x: 5.0,
            y: 35.0,
            modifiers: Modifiers::default(),
        },
        &r.ui,
    );
    r.e.draw(&mut screen, &r.ui);
    assert_ne!(screen.dots, vec![73; screen.dots.len()]);
}

#[test]
fn theme_uses_isolated_child_process() {
    let dir = std::env::temp_dir().join(format!("patch-theme-{}", std::process::id()));
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "editor::tests::dots::theme_child"])
        .env("PATCH_THEME_CHILD", "1")
        .env("FERRITRON_SETTINGS_DIR", &dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn theme_child() {
    if std::env::var_os("PATCH_THEME_CHILD").is_none() {
        return;
    }
    let mut r = Rig::new();
    let before = r.e.night;
    let theme = r.action(|a| matches!(a, Action::Theme));
    r.click(theme, Modifiers::default());
    assert_ne!(r.e.night, before);
    assert_eq!(Editor::new(&r.ui).night, r.e.night);
    assert_eq!(
        ferritron::settings::<PatchCanvas>()
            .get("light")
            .unwrap()
            .as_str(),
        Some(if r.e.night { "night" } else { "day" })
    );
}

#[test]
fn wheel_pans_in_dots_and_zoom_keeps_anchor() {
    let mut r = Rig::new();
    let before = r.e.pan;
    let point = Point::new(400.0, 250.0);
    r.e.input(
        &Input::Wheel {
            x: 400.0,
            y: 250.0,
            delta: 2.0,
            delta_x: -1.0,
            modifiers: Modifiers::default(),
        },
        &r.ui,
    );
    // Wheel notches retain the old point distance, converted into dots.
    let n = SCROLL_POINTS;
    assert_eq!(r.e.pan, before + Point::new(-n, 2.0 * n));
    let before = r.e.world(point);
    r.e.input(
        &Input::Wheel {
            x: 400.0,
            y: 250.0,
            delta: 3.0,
            delta_x: 0.0,
            modifiers: ctrl(),
        },
        &r.ui,
    );
    assert!((r.e.world(point) - before).length() < 1e-4);
    let before = r.e.pan;
    r.e.input(
        &Input::Wheel {
            x: 5.0,
            y: 100.0,
            delta: 3.0,
            delta_x: 0.0,
            modifiers: Modifiers::default(),
        },
        &r.ui,
    );
    assert_eq!(r.e.pan, before);
}

#[test]
fn ascii_picture_never_queries_a_font() {
    let before = crate::look::art::font_reads();
    let mut r = Rig::new();
    r.draw();
    r.e.sheet = true;
    r.draw();
    assert_eq!(crate::look::art::font_reads(), before);
    let mut s = Screen::new(100, 30);
    s.text("日本語", 0, 5, crate::look::palette::ICON, None);
    assert!(crate::look::art::font_reads() > before);
}

#[test]
fn fit_padding_resize_and_overlap_order() {
    let mut r = Rig::new();
    r.set(simple());
    r.ui.resize_for_tests(900.0, 560.0);
    r.e.fitted = false;
    r.draw();
    let patch = r.s.document.snapshot().patch;
    let [x, y, w, h] = layout::bounds(&patch).unwrap();
    let c = r.e.canvas(&r.ui);
    assert!((0.4..=1.0).contains(&r.e.zoom));
    assert!(r.e.screen(Point::new(x, y)).x >= c.x + 11.99);
    assert!(r.e.screen(Point::new(x + w, y + h)).x <= c.right() - 11.99);
    let pan = r.e.pan;
    r.ui.resize_for_tests(1100.0, 680.0);
    r.draw();
    assert_eq!(r.e.pan, pan + Point::new(50.0, 30.0));
    let mut patch = simple();
    patch.module_mut("filter").unwrap().at = [0.0, 30.0];
    r.set(patch);
    r.e.zoom = 1.0;
    r.e.pan = Point::new(150.0, 70.0);
    r.draw();
    let patch = r.s.document.snapshot().patch;
    let b = r.e.place(patch.module("filter").unwrap());
    let corner = Point::new((b.x + 1) as f32, (b.y + 16) as f32);
    assert_eq!(
        r.e.node_hit(&patch, corner).unwrap().id,
        "osc",
        "a rise corner gives way to another stage"
    );
    let centre = Point::new((b.x + b.w / 2) as f32, (b.top + 2) as f32);
    r.click(centre, Modifiers::default());
    assert_eq!(r.e.selected, ["filter"]);
}

#[test]
fn shelf_click_keeps_shifting_until_the_place_is_clear() {
    let mut r = Rig::new();
    r.set(Patch {
        name: "empty".into(),
        modules: vec![],
        cables: vec![],
    });
    let noise = r.action(|a| matches!(a, Action::Add("noise")));
    r.click(noise, Modifiers::default());
    r.click(noise, Modifiers::default());
    let patch = r.s.document.snapshot().patch;
    assert_eq!(patch.modules.len(), 2);
    assert!(
        node_rect(&patch.modules[0])
            .intersect(&node_rect(&patch.modules[1]))
            .is_empty()
    );
    assert_eq!(patch.modules[1].at[0] - patch.modules[0].at[0], 144.0);
    assert_eq!(patch.modules[1].at[1] - patch.modules[0].at[1], 144.0);
}

#[test]
fn value_bubbles_keep_units_and_hover_cursors() {
    assert_eq!(super::super::paint::level_label(-6.0), "-6 dB");
    assert_eq!(super::super::paint::level_label(-0.1), "0 dB");
    assert_eq!(super::super::paint::level_label(-0.5), "0 dB");
    assert_eq!(super::super::paint::level_label(2.5), "2 dB");
    let mut r = Rig::new();
    r.set(simple());
    for (at, expected) in [
        (r.pos("osc"), Cursor::Arrow),
        (r.port("osc", true, 0), Cursor::Crosshair),
        (Point::new(610.0, 320.0), Cursor::Grab),
        (r.cell("filter", 1), Cursor::ResizeVertical),
        (r.action(|a| matches!(a, Action::New)), Cursor::Hand),
        (
            r.action(|a| matches!(a, Action::Host("macro1", _))),
            Cursor::ResizeVertical,
        ),
        (
            r.action(|a| matches!(a, Action::Host("level", _))),
            Cursor::ResizeVertical,
        ),
    ] {
        r.pointer(at, 1, Modifiers::default());
        assert_eq!(r.ui.cursor(), expected);
    }
}

#[test]
fn meters_and_load_redraw_even_when_live_has_no_updates() {
    let mut r = Rig::new();
    let mut screen = r.draw();
    let before = screen.clone();
    r.e.frame_time = Some(Duration::from_secs(1));
    r.s.meters.push(0.5, 0.2);
    r.e.changed = false;
    r.e.draw(&mut screen, &r.ui);
    assert_eq!(r.e.bars, [0.5, 0.2]);
    assert_ne!(screen, before);
    r.e.frame_time = Some(Duration::from_secs(2));
    r.e.draw(&mut screen, &r.ui);
    assert!((r.e.bars[0] - 0.005).abs() < 1e-6);
    assert!((r.e.peaks[0] - 0.5 * (-0.8f32).exp()).abs() < 1e-6);
    let before = screen.clone();
    r.s.meters.set_load(0.7);
    r.e.draw(&mut screen, &r.ui);
    assert_eq!(r.e.load, 0.7);
    assert_ne!(screen, before);
}

#[test]
fn destructive_double_click_waits_for_a_separate_confirmation() {
    for open in [false, true] {
        let mut r = Rig::new();
        r.s.document.edit(|p| p.name = "changed".into());
        r.draw();
        let at = r.action(|a| {
            if open {
                matches!(a, Action::Open)
            } else {
                matches!(a, Action::New)
            }
        });
        r.click(at, Modifiers::default());
        let before = r.s.document.snapshot().patch;
        r.pointer(at, 3, Modifiers::default());
        r.pointer(at, 2, Modifiers::default());
        assert_eq!(r.s.document.snapshot().patch, before);
        assert!(r.e.request.is_none());
        assert!(r.e.confirm.is_some());
        assert_eq!(
            r.e.header_name(
                if open {
                    HeaderKey::Open
                } else {
                    HeaderKey::New
                },
                &r.ui
            ),
            Editor::message(&r.ui, "Discard changes", "変更を捨てる")
        );
    }
}

#[test]
fn layout_keys_belong_to_the_host_and_play_names_follow_state() {
    let mut r = Rig::new();
    for standalone in [false, true] {
        r.s.standalone
            .store(standalone, std::sync::atomic::Ordering::Relaxed);
        for c in ['F', 'L', 'P'] {
            assert_eq!(
                r.e.wants_key(Key::Character(c), Modifiers::default()),
                standalone
            );
        }
    }
    r.e.run = true;
    assert_eq!(
        r.e.header_name(HeaderKey::Play, &r.ui),
        Editor::message(&r.ui, "Stop", "止める")
    );
    r.e.run = false;
    assert_eq!(
        r.e.header_name(HeaderKey::Play, &r.ui),
        Editor::message(&r.ui, "Play", "鳴らす")
    );
}

#[test]
fn typing_status_and_error_share_ranges_and_wrapping_keeps_words() {
    let mut r = Rig::new();
    r.set(simple());
    r.pointer(r.cell("filter", 1), 3, Modifiers::default());
    let patch = r.s.document.snapshot().patch;
    let status = r.e.status(&patch, &r.ui);
    assert_eq!(status.1, "filter.cutoff");
    assert_eq!(
        status.2,
        Editor::message(&r.ui, "20..20000 Hz", "20〜20000 Hz")
    );
    let range = crate::message::value_range(&patch.module("filter").unwrap().spec.params[1]);
    assert_eq!(range.ja, "20〜20000 Hz");
    let lines = super::super::status::wrap("alpha beta gamma delta epsilon zeta eta theta", 40);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "alpha");
    assert!(lines[2].ends_with("..."));
}

#[test]
fn silent_meter_tail_finishes_and_retains_the_frame() {
    let mut r = Rig::new();
    let mut screen = r.draw();
    r.e.peaks = [0.5; 2];
    r.e.bars = [0.5; 2];
    r.e.frame_time = Some(Duration::from_secs(10));
    r.e.draw(&mut screen, &r.ui);
    assert_eq!(r.e.peaks, [0.0; 2]);
    assert_eq!(r.e.bars, [0.0; 2]);
    screen.dots.fill(73);
    r.e.frame_time = Some(Duration::from_secs(11));
    r.e.draw(&mut screen, &r.ui);
    assert!(screen.dots.iter().all(|&v| v == 73));
}
