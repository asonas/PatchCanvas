use super::*;

#[test]
fn png_scenarios() {
    let Some(dir) = std::env::var_os("PATCH_CANVAS_SHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    fn shot(r: &mut Rig, dir: &std::path::Path, name: &str) {
        let screen = r.draw();
        let grid = Grid::of(&r.ui);
        super::super::picture::image(
            &screen,
            r.e.palette(),
            Grid { px: 4, ..grid },
            screen.w as u32 * 4,
            screen.h as u32 * 4,
        )
        .save_png(dir.join(format!(
            "{name}-{}.png",
            if r.e.night { "night" } else { "day" }
        )))
        .unwrap();
    }
    for night in [false, true] {
        let mut r = Rig::new();
        r.e.night = night;
        shot(&mut r, &dir, "initial");
        r.e.toggle_drawer(&r.ui);
        r.draw();
        let song = r.action(|a| matches!(a, Action::Preset(4)));
        r.click(song, Modifiers::default());
        shot(&mut r, &dir, "presets");
        r.s.document.edit(|p| p.name = "edited song".into());
        r.draw();
        let bass = r.action(|a| matches!(a, Action::Preset(0)));
        r.click(bass, Modifiers::default());
        shot(&mut r, &dir, "presets-bin");
        r.key(Key::Escape, Modifiers::default());
        r.e.toggle_drawer(&r.ui);
        r.s.document.preset(5);
        r.e.fitted = false;
        r.draw();
        r.e.fresh = Some(r.e.started.elapsed() + Duration::from_secs(2));
        shot(&mut r, &dir, "reloaded");
        r.e.fresh = None;
        r.e.selected = vec!["filter".into()];
        r.e.last_selected = Some("filter".into());
        shot(&mut r, &dir, "selected");
        let pan = r.e.pan;
        r.e.pan.y = TOP as f32 - 50.0;
        r.e.pan.x = LEFT as f32 - 100.0;
        shot(&mut r, &dir, "edge");
        r.e.pan = pan;
        r.e.pointer = r.cell("filter", 1);
        shot(&mut r, &dir, "hover");
        r.pointer(r.cell("filter", 1), 3, Modifiers::default());
        r.text("1200");
        shot(&mut r, &dir, "typing");
        r.key(Key::Escape, Modifiers::default());
        r.click(r.cell("osc", 0), Modifiers::default());
        shot(&mut r, &dir, "choices");
        r.key(Key::Escape, Modifiers::default());
        r.e.drag = Some(Drag::Cable {
            fixed: Socket {
                port: port("osc", 0),
                output: true,
            },
            removed: None,
        });
        r.e.pointer = Point::new(430.0, 270.0);
        shot(&mut r, &dir, "wire");
        r.e.drag = None;
        r.e.drag = Some(Drag::Marquee {
            start: Point::new(250.0, 40.0),
            base: vec![],
        });
        r.e.pointer = Point::new(430.0, 280.0);
        shot(&mut r, &dir, "lasso");
        r.e.drag = None;
        r.e.drag = Some(Drag::Add {
            kind: "reverb",
            start: Point::ZERO,
        });
        shot(&mut r, &dir, "ghost");
        r.e.drag = None;
        r.e.sheet = true;
        shot(&mut r, &dir, "sheet");
        r.e.sheet = false;
        r.e.notice = Some(Notice::error(crate::message::Message::new(
            "line 12: filter: Cutoff: 90000 Hz is out of range (20..20000 Hz)",
            "12 行目: filter: Cutoff: 90000 Hz は範囲外です（20〜20000 Hz）",
        )));
        shot(&mut r, &dir, "notice");
        r.e.notice = None;
        r.s.document.edit(|p| p.name = "changed".into());
        r.draw();
        let new = r.action(|a| matches!(a, Action::New));
        r.click(new, Modifiers::default());
        shot(&mut r, &dir, "discard");
        r.key(Key::Escape, Modifiers::default());
        r.click(r.pos("filter"), Modifiers::default());
        let rename = r.action(|a| matches!(a, Action::Rename(_)));
        r.click(rename, Modifiers::default());
        shot(&mut r, &dir, "rename");
        r.key(Key::Escape, Modifiers::default());
        r.ui.resize_for_tests(900.0, 560.0);
        r.e.fitted = false;
        r.draw();
        shot(&mut r, &dir, "small");
        r.ui.resize_for_tests(2600.0, 1700.0);
        r.e.fitted = false;
        r.draw();
        shot(&mut r, &dir, "large");
        r.ui.resize_for_tests(1280.0, 780.0);
        let mut patch = simple();
        patch.connect(port("filter", 0), port("scale", 0)).unwrap();
        patch.connect(port("scale", 0), port("filter", 0)).unwrap();
        r.set(patch);
        r.e.cable = r.s.document.snapshot().patch.cables.last().cloned();
        shot(&mut r, &dir, "feedback");
        let mut patch = Patch {
            name: "all".into(),
            modules: vec![],
            cables: vec![],
        };
        for (i, spec) in CATALOGUE.iter().enumerate() {
            patch.add(spec.kind, [(i % 5) as f32 * 208.0, (i / 5) as f32 * 184.0]);
        }
        r.set(patch);
        shot(&mut r, &dir, "all");
        r.e.zoom_at(r.e.canvas(&r.ui).center(), 0.25);
        shot(&mut r, &dir, "far");
        r.e.zoom_at(r.e.canvas(&r.ui).center(), 2.0);
        shot(&mut r, &dir, "near");
        r.set(Patch {
            name: "empty".into(),
            modules: vec![],
            cables: vec![],
        });
        shot(&mut r, &dir, "empty");
    }
}
