use super::*;
use crate::look::{
    paint::{DRAWER, drawer_cell},
    palette::Ramp,
};

fn toggle(r: &mut Rig) {
    let at = r.action(|a| matches!(a, Action::Drawer));
    r.click(at, Modifiers::default());
}
fn choose(r: &mut Rig, index: usize) {
    let at = r.action(|a| matches!(a, Action::Preset(i) if *i == index));
    r.click(at, Modifiers::default());
}

#[test]
fn drawer_fits_all_presets_and_refits_only_an_untouched_view() {
    for size in [(1280., 780.), (900., 560.)] {
        let mut r = Rig::new();
        r.ui.resize_for_tests(size.0, size.1);
        r.e.fitted = false;
        r.draw();
        let old = r.e.canvas(&r.ui);
        toggle(&mut r);
        let canvas = r.e.canvas(&r.ui);
        assert_eq!(canvas.y, old.y + DRAWER as f32);
        assert_eq!(canvas.h, old.h - DRAWER as f32);
        assert_eq!(canvas.bottom(), old.bottom());
        let grid = Grid::of(&r.ui);
        let cells =
            r.e.hits
                .iter()
                .filter(|h| matches!(h.action, Action::Preset(_)))
                .collect::<Vec<_>>();
        assert_eq!(cells.len(), 11);
        for h in cells {
            assert!(h.rect.x >= LEFT as f32 && h.rect.right() <= grid.w as f32);
            assert!(h.rect.y >= TOP as f32 && h.rect.bottom() <= canvas.y);
        }
        let fit = (r.e.zoom, r.e.pan);
        r.e.fit(&r.s.document.snapshot().patch, &r.ui, false);
        assert_eq!((r.e.zoom, r.e.pan), fit);
        r.e.pan = r.e.pan + Point::new(13., -7.);
        let moved = (r.e.zoom, r.e.pan);
        toggle(&mut r);
        assert_eq!((r.e.zoom, r.e.pan), moved);
        r.e.fit(&r.s.document.snapshot().patch, &r.ui, false);
        r.e.zoom_at(r.e.canvas(&r.ui).center(), 1.5);
        let zoomed = (r.e.zoom, r.e.pan);
        toggle(&mut r);
        assert_eq!((r.e.zoom, r.e.pan), zoomed);
        choose(&mut r, 4);
        let [x, y, w, h] = layout::bounds(&r.s.document.snapshot().patch).unwrap();
        let content = Rect::new(
            r.e.pan.x + x * r.e.zoom,
            r.e.pan.y + y * r.e.zoom,
            w * r.e.zoom,
            h * r.e.zoom,
        );
        let canvas = r.e.canvas(&r.ui);
        assert!(content.x >= canvas.x && content.right() <= canvas.right());
        assert!(content.y >= canvas.y && content.bottom() <= canvas.bottom());
    }
}

#[test]
fn preset_confirmation_is_consecutive_and_double_click_cannot_discard() {
    let mut r = Rig::new();
    toggle(&mut r);
    choose(&mut r, 4);
    assert_eq!(r.s.document.snapshot().patch.name, "song");
    assert!(r.e.drawer && r.e.selected.is_empty());
    assert!(r.s.document.snapshot().file.is_none());
    let old_trace = r.s.link.trace("clock", "clock").unwrap();
    choose(&mut r, 4);
    assert!(!Arc::ptr_eq(
        &old_trace,
        &r.s.link.trace("clock", "clock").unwrap()
    ));
    r.s.document.edit(|p| p.name = "changed".into());
    r.draw();
    choose(&mut r, 0);
    assert_eq!(
        r.e.confirm,
        Some((Confirm::Preset(0), r.s.document.revision()))
    );
    let at = r.action(|a| matches!(a, Action::Preset(0)));
    r.pointer(at, 3, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.name, "changed");
    let screen = r.draw();
    let a = drawer_cell(screen.w, 0);
    assert!(
        screen
            .dots
            .iter()
            .enumerate()
            .any(|(i, &c)| c == Ramp::Gate.shade(2)
                && a.contains(
                    (i % screen.w as usize) as f64,
                    (i / screen.w as usize) as f64
                ))
    );
    // A different preset starts its own confirmation.
    choose(&mut r, 1);
    assert_eq!(r.s.document.snapshot().patch.name, "changed");
    choose(&mut r, 1);
    assert_eq!(r.s.document.snapshot().patch.name, "synth");
    assert!(r.e.confirm.is_none() && r.e.drawer);
    r.key(Key::Space, Modifiers::default());
    choose(&mut r, 2);
    assert_eq!(r.ui.value("run"), 0.);
    assert_eq!(r.s.document.snapshot().patch.name, "chord");
}

#[test]
fn drawer_escape_focus_and_typing_priorities() {
    let mut r = Rig::new();
    r.key(Key::Character('P'), Modifiers::default());
    assert!(r.e.drawer);
    r.e.input(&Input::Focus(false), &r.ui);
    assert!(r.e.drawer);
    r.e.sheet = true;
    r.key(Key::Escape, Modifiers::default());
    assert!(!r.e.sheet && r.e.drawer);
    r.s.document.edit(|p| p.name = "changed".into());
    r.draw();
    choose(&mut r, 0);
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.confirm.is_none() && r.e.drawer);
    r.e.drag = Some(Drag::Cable {
        fixed: Socket {
            port: port("osc", 0),
            output: true,
        },
        removed: None,
    });
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.drag.is_none() && r.e.drawer);
    r.e.choices = Some(("osc".into(), 0));
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.choices.is_none() && r.e.drawer);
    r.e.type_value("osc".into(), None, Rect::new(100., 100., 100., 20.), &r.ui);
    r.key(Key::Character('P'), Modifiers::default());
    r.text("p");
    assert_eq!(r.e.typing.as_ref().unwrap().text, "p");
    assert!(r.e.drawer);
    r.key(Key::Escape, Modifiers::default());
    assert!(r.e.typing.is_none() && r.e.drawer);
    r.key(Key::Escape, Modifiers::default());
    assert!(!r.e.drawer);
    let name =
        r.e.header_name(crate::look::paint::HeaderKey::Drawer, &r.ui);
    assert_eq!(name, Editor::message(&r.ui, "Presets", "プリセット"));
}

#[test]
fn baseline_lights_the_stage_until_saved_and_initial_editor_offers_presets() {
    let mut r = Rig::new();
    assert!(!r.e.drawer);
    assert!(Editor::new(&r.ui).drawer);
    toggle(&mut r);
    let check = |r: &mut Rig, lit: bool| {
        let screen = r.draw();
        let a = drawer_cell(screen.w, 5);
        assert_eq!(
            screen.dots[((a.y + a.h - 12) * screen.w + a.x + 1) as usize],
            if lit {
                Ramp::Gate.shade(4)
            } else {
                crate::look::palette::PANEL_HI
            }
        );
    };
    check(&mut r, true);
    r.s.document.edit(|p| p.name = "saved variation".into());
    check(&mut r, true);
    assert!(!Editor::new(&r.ui).drawer);
    let path = std::path::PathBuf::from(
        std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()),
    )
    .join(format!(
        "preset-baseline-{}-{}.patch",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    r.s.document.save_as(&path).unwrap();
    check(&mut r, false);
    assert!(!Editor::new(&r.ui).drawer);
    choose(&mut r, 5);
    assert!(r.s.document.snapshot().file.is_none());
    check(&mut r, true);
    std::fs::remove_file(path).unwrap();

    // What an earlier version saved: its own default, which is no preset of this one.
    let old =
        r.s.document
            .snapshot()
            .patch
            .to_text()
            .replace("level = 6", "level = 0");
    assert!(old.contains("level = 0"));
    let state = crate::patch::StateText {
        patch: old.clone(),
        baseline: old,
        dirty: false,
        file: None,
    }
    .encode();
    r.s.document.from_state(&state).unwrap();
    assert!(r.s.document.snapshot().preset.is_none());
    assert!(Editor::new(&r.ui).drawer);
}
