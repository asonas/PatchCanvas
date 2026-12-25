use super::*;

#[test]
fn reload_flash_expires_once_and_is_not_replayed_on_open() {
    let mut r = Rig::new();
    r.ui.edit("run", 0.0);
    r.draw();
    let path = std::env::temp_dir().join(format!("reload-flash-{}.patch", std::process::id()));
    r.s.document.save_as(&path).unwrap();
    r.draw();
    let mut patch = (*r.s.document.snapshot().patch).clone();
    patch.name = "external".into();
    std::fs::write(&path, patch.to_text()).unwrap();
    r.e.frame_time = Some(Duration::from_secs(1));
    r.s.document.poll_file();
    r.draw();
    assert!(r.s.document.snapshot().notice.is_none());
    assert_eq!(r.e.fresh, Some(Duration::from_secs(3)));
    assert_eq!(r.e.next_frame(), Some(Duration::from_secs(2)));
    let reopened = Editor::new(&r.ui);
    assert!(reopened.fresh.is_none());
    r.e.frame_time = Some(Duration::from_secs(3));
    r.draw();
    assert!(r.e.fresh.is_none());
    assert_eq!(r.e.next_frame(), None);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn editing_and_file_errors_use_distinct_slip_icons() {
    let mut r = Rig::new();
    r.set(simple());
    r.pointer(r.cell("filter", 1), 3, Modifiers::default());
    r.text("99999999");
    r.key(Key::Enter, Modifiers::default());
    assert_eq!(r.e.notice.as_ref().unwrap().icon, Some("warn"));
    let invalid = Patch::parse("name = [").unwrap_err();
    assert_eq!(Notice::error(invalid.into()).icon, Some("torn"));
}

#[test]
fn edge_selection_actions_are_inside_the_canvas_and_clickable() {
    let mut r = Rig::new();
    r.set(simple());
    r.e.zoom = 1.0;
    r.e.pan = Point::new(LEFT as f32 - 20.0, TOP as f32 - 20.0);
    r.e.selected = vec!["osc".into()];
    r.e.last_selected = Some("osc".into());
    r.draw();
    let c = Editor::canvas(&r.ui);
    for a in &r.e.hits {
        if matches!(a.action, Action::Duplicate | Action::Delete) {
            assert!(a.rect.x >= c.x + 2.0 && a.rect.y >= c.y + 2.0);
            assert!(a.rect.right() <= c.right() - 2.0 && a.rect.bottom() <= c.bottom() - 2.0);
        }
    }
    let duplicate = r.action(|a| matches!(a, Action::Duplicate));
    r.click(duplicate, Modifiers::default());
    assert_eq!(r.s.document.snapshot().patch.modules.len(), 4);
    r.s.document
        .edit(|p| p.connect(port("osc", 0), port("filter", 0)).unwrap());
    r.e.cable = r.s.document.snapshot().patch.cables.first().cloned();
    r.e.selected.clear();
    r.e.pan = Point::new(LEFT as f32 + 20.0, TOP as f32 - 45.0);
    r.draw();
    let plug = r.action(|a| matches!(a, Action::Disconnect(_)));
    assert!(plug.y >= c.y + 2.0);
    r.click(plug, Modifiers::default());
    assert!(r.s.document.snapshot().patch.cables.is_empty());
    r.e.pan = Point::new(-2000.0, -2000.0);
    r.draw();
    assert!(
        !r.e.hits
            .iter()
            .any(|h| matches!(h.action, Action::Duplicate | Action::Delete))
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
    assert!(r.e.confirm.is_some());
    assert!(r.e.notice.is_none());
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
            .args([
                "--exact",
                "editor::tests::files::file_dialog_child",
                "--nocapture",
            ])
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
    if mode == "save-as" {
        r.draw();
        let save = r.action(|a| matches!(a, Action::Save(_)));
        r.click(save, shift());
    } else if mode == "save" {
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
            assert_eq!(r.e.notice.as_ref().unwrap().icon, Some("torn"));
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
fn bilingual_notices_and_patch_errors_keep_line_and_reason() {
    let mut r = Rig::new();
    r.s.document.edit(|p| p.name = "changed".into());
    r.draw();
    r.click(r.action(|a| matches!(a, Action::New)), Modifiers::default());
    assert!(r.e.confirm.is_some());
    assert!(r.e.notice.is_none());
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
