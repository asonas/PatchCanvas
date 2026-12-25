use crate::{
    PatchCanvas, Shared, catalogue::*, document::Document, engine::Link, layout, patch::*,
};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
fn echo() -> Patch {
    Patch::parse(include_str!("../patches/echo_pluck.patch")).unwrap()
}

fn doc() -> Document {
    Document::new(Arc::new(Link::new()))
}

struct File(PathBuf);

impl File {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "patch-canvas-test-{}-{}.patch",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        )))
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn port(id: &str, i: usize) -> Port {
    Port {
        module: id.into(),
        port: i,
    }
}

#[test]
fn catalogue_roundtrip_and_documentation() {
    let mut p = echo();
    for s in CATALOGUE {
        p.add(s.kind, [12.5, 40.25]);
    }
    assert_eq!(Patch::parse(&p.to_text()).unwrap(), p);
    assert_eq!(Patch::parse(&echo().to_text()).unwrap(), echo());
    let docs = include_str!("../docs/patch-format.md");
    let rows: Vec<_> = docs
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| type") && !l.starts_with("| ---"))
        .collect();
    assert_eq!(rows.len(), CATALOGUE.len());
    for s in CATALOGUE {
        let row = format!(
            "| {} | {} | {} | {} |",
            s.kind,
            s.params
                .iter()
                .map(|p| p.key)
                .collect::<Vec<_>>()
                .join(", "),
            s.inputs
                .iter()
                .map(|p| p.key)
                .collect::<Vec<_>>()
                .join(", "),
            s.outputs
                .iter()
                .map(|p| p.key)
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert!(rows.contains(&row.as_str()));
        for p in s.params {
            assert_eq!(p.parse(&p.display(p.default)), Some(p.clamp(p.default)));
            assert_eq!(p.clamp(f32::NAN), p.clamp(p.default));
        }
    }
    let freq = &spec("oscillator").unwrap().params[1];
    assert_eq!(freq.parse("1.2k"), Some(1200.0));
    assert_eq!(freq.parse("1.2 kHz"), Some(1200.0));
    let attack = &spec("adsr_envelope").unwrap().params[0];
    assert_eq!(attack.parse("250 ms"), Some(0.25));
    assert!((freq.to_unit(freq.from_unit(0.5)) - 0.5).abs() < 0.001);
}

#[test]
fn actionable_errors() {
    for (text, expected, names) in [
        (
            "name='x'\n[modules.osc]\ntype='ocsillator'",
            "unknown type",
            "oscillator, noise",
        ),
        (
            "name='x'\n[modules.osc]\ntype='oscillator'\nfrequncy=2",
            "unknown parameter",
            "frequency",
        ),
        (
            "name='x'\n[modules.osc]\ntype='oscillator'\nfrequency=1",
            "out of range",
            "20..20000",
        ),
        (
            "name='x'\ncables=['osc.no -> osc.pitch_cv']\n[modules.osc]\ntype='oscillator'",
            "unknown output port",
            "out",
        ),
        ("name = [\n", "invalid TOML", "expected"),
    ] {
        let err = Patch::parse(text).unwrap_err();
        assert!(err.line.is_some(), "{err}");
        assert!(err.to_string().contains(expected), "{err}");
        assert!(err.to_string().contains(names), "{err}");
    }
    for text in [
        "name='x'\n[modules.A]\ntype='noise'",
        "name='x'\n[modules.a]\ntype='noise'\n[modules.a]\ntype='noise'",
        "name='x'\ncables=['missing.out -> a.in']\n[modules.a]\ntype='scale'",
        "name='x'\ncables=['a.out -> a.in','a.out -> a.in']\n[modules.a]\ntype='scale'",
    ] {
        assert!(Patch::parse(text).is_err());
    }
}

#[test]
fn diagnostic_spans_and_single_line_syntax() {
    for (text, expected) in [
        (
            "name='x'\ncables=['osc.out -> filter.in']\n [modules.osc] # comment\ntype='osc'",
            4,
        ),
        (
            "name='x'\ncables=['osc.out -> filter.in']\nmodules.osc.type='osc'",
            3,
        ),
        ("name='extra'\nextra=1", 2),
        ("name='BAD'\n[modules.BAD]\ntype='noise'", 2),
        (
            "name='x'\ncables=[\n'a.out -> a.in',\n'a.out -> a.in',\n]\n[modules.a]\ntype='scale'",
            4,
        ),
        (
            "name='a.bad'\ncables=[\n'a.bad -> a.in'\n]\n[modules.a]\ntype='scale'",
            3,
        ),
    ] {
        assert_eq!(
            Patch::parse(text).unwrap_err().line,
            Some(expected),
            "{text}"
        );
    }
    let error = Patch::parse("name='x'\n\nbroken = @").unwrap_err();
    assert_eq!(error.line, Some(3));
    assert_eq!(error.to_string().lines().count(), 1);
    assert!(error.to_string().starts_with("line 3: invalid TOML:"));
    for value in ["0", "2", "'bogus'"] {
        let error = Patch::parse(&format!(
            "name='x'\n[modules.a]\ntype='oscillator'\nwaveform={value}"
        ))
        .unwrap_err();
        assert_eq!(error.line, Some(4));
        assert!(error.text.en.contains("sine, triangle, saw, square"));
    }
}

#[test]
fn numeric_choices_match_labels() {
    let p = Patch::parse(
        "name='macro'\n[modules.a]\ntype='macro'\nnumber=1\n[modules.b]\ntype='macro'\nnumber='1'",
    )
    .unwrap();
    assert_eq!(p.modules[0].values[0], 0.0);
    assert_eq!(p.modules[1].values[0], 0.0);
    assert_eq!(Patch::parse(&p.to_text()).unwrap(), p);
}

#[test]
fn geometry_and_arrangement() {
    let p = echo();
    let osc = p.module("osc").unwrap();
    assert_eq!(osc.at, [0.0, 0.0]);
    assert_eq!(layout::size(osc.spec), [144.0, 136.0]);
    assert_eq!(p.module("clock").unwrap().at[1], 184.0);
    for (id, x) in [("filter", 208.0), ("vca", 416.0), ("delay", 624.0)] {
        assert_eq!(p.module(id).unwrap().at[0], x);
    }
    let b = layout::bounds(&p).unwrap();
    let center = b[1] + b[3] / 2.0;
    for x in [0.0, 208.0, 416.0, 624.0, 832.0] {
        let column = Patch {
            name: String::new(),
            modules: p.modules.iter().filter(|m| m.at[0] == x).cloned().collect(),
            cables: vec![],
        };
        let b = layout::bounds(&column).unwrap();
        assert_eq!(b[1] + b[3] / 2.0, center);
    }
    let text = "name='x'\n[modules.a]\ntype='noise'\nat=[0,0]\n[modules.b]\ntype='noise'";
    let p = Patch::parse(text).unwrap();
    assert!(p.modules[1].at[1] >= layout::size(p.modules[0].spec)[1] + 36.0);
}

#[test]
fn feedback_and_edits() {
    assert!(echo().feedback_cables().iter().all(|b| !*b));
    let mut p = Patch {
        name: "cycles".into(),
        modules: vec![],
        cables: vec![],
    };
    for _ in 0..3 {
        p.add("scale", [0.0, 0.0]);
    }
    for (a, b) in [
        ("scale", "scale_2"),
        ("scale_2", "scale"),
        ("scale_2", "scale_3"),
        ("scale_3", "scale_2"),
        ("scale_3", "scale_3"),
    ] {
        p.connect(port(a, 0), port(b, 0)).unwrap();
    }
    let flags = p.feedback_cables();
    assert_eq!(flags, vec![false, true, false, true, true]);
    p.cables = p
        .cables
        .into_iter()
        .zip(flags)
        .filter_map(|(c, f)| (!f).then_some(c))
        .collect();
    assert!(p.feedback_cables().iter().all(|f| !*f));
    let original = p.clone();
    let ids = p.duplicate(&["scale".into(), "scale_2".into()]);
    assert_eq!(ids.len(), 2);
    assert_eq!(p.cables.len(), 3);
    p.rename(&ids[0], "copied").unwrap();
    assert!(p.cables.iter().any(|c| c.from.module == "copied"));
    p.remove(&["copied".into(), ids[1].clone()]);
    assert!(p.same_structure(&original));
    p.set_value("scale", 0, 100.0);
    assert_eq!(p.module("scale").unwrap().values[0], 10.0);
    assert!(p.same_structure(&original));
}

#[test]
fn gestures_dirty_and_state() {
    let d = doc();
    let initial = d.snapshot().patch;
    let revision = d.revision();
    d.begin_gesture();
    d.edit(|p| p.set_value("osc", 1, 440.0));
    d.edit(|p| p.set_value("osc", 1, 880.0));
    d.end_gesture();
    assert!(d.revision() > revision);
    assert!(d.snapshot().dirty);
    assert!(d.undo());
    assert!(!d.snapshot().dirty);
    assert_eq!(d.snapshot().patch, initial);
    assert!(!d.undo());
    assert!(d.redo());
    let state = d.to_state();
    let other = doc();
    other.from_state(&state).unwrap();
    assert_eq!(other.snapshot().patch, d.snapshot().patch);
    assert!(other.snapshot().dirty);
    assert_eq!(other.to_state(), state);
    assert!(d.from_state("broken").is_err());
}

#[test]
fn external_changes_and_atomic_save() {
    let file = File::new();
    let d = doc();
    d.save_as(&file.0).unwrap();
    let baseline = d.snapshot().patch;
    let mut p = echo();
    p.name = "external longer name".into();
    fs::write(&file.0, p.to_text()).unwrap();
    d.poll_file();
    assert_eq!(*d.snapshot().patch, p);
    assert!(!d.snapshot().dirty);
    assert!(d.undo());
    assert_eq!(d.snapshot().patch, baseline);
    assert!(d.snapshot().dirty);
    d.save().unwrap();
    d.edit(|p| p.name = "local".into());
    p.name = "another external name".into();
    fs::write(&file.0, p.to_text()).unwrap();
    d.poll_file();
    assert_eq!(d.snapshot().patch.name, "local");
    assert!(d.snapshot().disk_changed);
    d.reload().unwrap();
    assert_eq!(*d.snapshot().patch, p);
    assert!(!d.snapshot().dirty);
    assert!(d.undo());
    assert_eq!(d.snapshot().patch.name, "local");
    d.reload().unwrap();
    fs::write(&file.0, "name = [").unwrap();
    d.poll_file();
    assert!(
        !d.snapshot()
            .notice
            .as_ref()
            .is_some_and(|n| n.icon.is_some())
    );
    d.poll_file();
    assert!(d.snapshot().notice.as_ref().unwrap().icon.is_some());
    assert_eq!(*d.snapshot().patch, p);
    let state = d.to_state();
    let other = doc();
    other.from_state(&state).unwrap();
    assert!(other.snapshot().disk_changed);
    assert_eq!(other.snapshot().patch, d.snapshot().patch);
    d.save().unwrap();
    let revision = d.revision();
    d.poll_file();
    assert_eq!(revision, d.revision());
    assert!(!d.snapshot().disk_changed);
}

#[test]
fn history_limit_and_callbacks() {
    let d = doc();
    let calls = Arc::new(AtomicU64::new(0));
    let c = calls.clone();
    d.on_change(move |s| {
        assert!(s.contains("patch"));
        c.fetch_add(1, Ordering::Relaxed);
    });
    for i in 0..205 {
        d.edit(|p| p.name = format!("edit-{i}"));
    }
    let mut count = 0;
    while d.undo() {
        count += 1;
    }
    assert_eq!(count, 200);
    assert_eq!(calls.load(Ordering::Relaxed), 405);
}

#[test]
fn harness_silence_and_state() {
    use ferritron::testing::Harness;
    let mut h = Harness::<PatchCanvas>::new(48000.0, 128);
    let shared = h.instance().shared::<Shared>().unwrap();
    shared.document.edit(|p| p.name = "saved test".into());
    let text = h.instance().store().get_str("patch").unwrap();
    let mut l = [1.0; 128];
    let mut r = [1.0; 128];
    assert!(h.process(&mut [&mut l, &mut r]));
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(l.iter().any(|&v| v != 0.0));
    let state = h.save_state();
    let mut other = Harness::<PatchCanvas>::new(48000.0, 128);
    assert!(other.load_state(&state));
    assert_eq!(other.instance().store().get_str("patch").unwrap(), text);
    let shared = other.instance().shared::<Shared>().unwrap();
    shared.sync_restore(other.instance()).unwrap();
    assert_eq!(shared.document.snapshot().patch.name, "saved test");
}

#[test]
fn meters_keep_peaks_until_read() {
    let m = crate::Meters::default();
    m.push(-0.5, 0.2);
    m.push(0.1, -0.8);
    assert_eq!(m.take(), [0.5, 0.8]);
    assert_eq!(m.take(), [0.0, 0.0]);
    m.set_load(0.25);
    assert_eq!(m.load(), 0.25);
}

#[test]
fn every_patch_diagnostic_has_both_languages_and_a_line() {
    for (text, line) in [
        ("name='x'\nbad=@", 2),
        ("name='x'\nextra=0", 2),
        ("name=0", 1),
        ("name='x'\nmodules=[]", 2),
        ("name='x'\n[modules.BAD]\ntype='noise'", 2),
        ("name='x'\nmodules.a=0", 2),
        ("name='x'\n[modules.a]\ntype='missing'", 3),
        ("name='x'\n[modules.a]\ntype='noise'\nextra=0", 4),
        ("name='x'\n[modules.a]\ntype='filter'\ncutoff=9999999", 4),
        ("name='x'\n[modules.a]\ntype='filter'\ncutoff='abc'", 4),
        (
            "name='x'\n[modules.a]\ntype='oscillator'\nwaveform='pulse'",
            4,
        ),
        ("name='x'\n[modules.a]\ntype='noise'\nat=[0]", 4),
        ("name='x'\n[modules.a]\ntype='noise'\nat=[nan,0]", 4),
        ("name='x'\ncables=0", 2),
        ("name='x'\ncables=[0]", 2),
        ("name='x'\ncables=['a']", 2),
        ("name='x'\ncables=['a -> a']", 2),
        ("name='x'\ncables=['missing.out -> a.in']", 2),
        (
            "name='x'\ncables=['a.bad -> a.in']\n[modules.a]\ntype='scale'",
            2,
        ),
        (
            "name='x'\ncables=['a.out -> a.bad']\n[modules.a]\ntype='scale'",
            2,
        ),
        (
            "name='x'\ncables=['a.out -> a.in', 'a.out -> a.in']\n[modules.a]\ntype='scale'",
            2,
        ),
    ] {
        let error = Patch::parse(text).unwrap_err();
        assert_eq!(error.line, Some(line), "{text}");
        let message = crate::message::Message::from(error);
        assert!(message.en.starts_with(&format!("line {line}:")));
        assert!(message.ja.starts_with(&format!("{line} 行目:")));
        assert!(
            message
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)),
            "{}",
            message.ja
        );
    }
}

#[test]
fn value_diagnostics_keep_value_and_range() {
    for (body, en, ja) in [
        (
            "[modules.filter]\ntype='filter'\ncutoff=9999999",
            "filter.cutoff: 9999999 is out of range (20..20000 Hz)",
            "filter.cutoff: 9999999 は範囲外です（20〜20000 Hz）",
        ),
        (
            "[modules.filter]\ntype='filter'\ncutoff='abc'",
            "filter.cutoff: \"abc\" is not a number (20..20000 Hz)",
            "filter.cutoff: \"abc\" を数として読めません（20〜20000 Hz）",
        ),
        (
            "[modules.osc]\ntype='oscillator'\nwaveform='pulse'",
            "osc.waveform: \"pulse\" is not a choice (sine, triangle, saw, square)",
            "osc.waveform: \"pulse\" は選べません（sine、triangle、saw、square）",
        ),
    ] {
        let error = Patch::parse(&format!("name='x'\n{body}")).unwrap_err();
        assert_eq!(error.text.en, en);
        assert_eq!(error.text.ja, ja);
    }
}

#[test]
fn state_io_and_edit_diagnostics_are_bilingual() {
    use crate::message::Message;
    for text in [
        "patch=@",
        "",
        "patch=''",
        "patch=''\ndirty=true",
        "patch=''\ndirty=false\nfile=0",
    ] {
        let error = crate::patch::StateText::parse(text).err().unwrap();
        assert!(!error.en.is_empty());
        assert!(
            error
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c))
        );
    }
    for kind in [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::IsADirectory,
        std::io::ErrorKind::ReadOnlyFilesystem,
        std::io::ErrorKind::StorageFull,
        std::io::ErrorKind::Other,
    ] {
        let error = Message::from(std::io::Error::new(kind, "original English reason"));
        assert_eq!(error.en, "original English reason");
        assert!(
            error
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c))
        );
        assert_eq!(
            error.ja.contains("（original English reason）"),
            kind == std::io::ErrorKind::Other
        );
        assert_eq!(error.to_string(), error.en);
        assert_eq!(error.get("ja-JP"), error.ja);
        assert_eq!(error.get("en"), error.en);
    }
    let mut patch =
        Patch::parse("name='x'\n[modules.a]\ntype='scale'\n[modules.b]\ntype='scale'").unwrap();
    for (old, new) in [("a", "BAD"), ("a", "b"), ("missing", "new")] {
        let error = patch.rename(old, new).unwrap_err();
        assert!(!error.en.is_empty());
        assert!(
            error
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c))
        );
    }
    for (id, port) in [("missing", 0), ("a", 99)] {
        let error = patch
            .connect(
                crate::patch::Port {
                    module: id.into(),
                    port,
                },
                crate::patch::Port {
                    module: "b".into(),
                    port: 0,
                },
            )
            .unwrap_err();
        assert!(!error.0.en.is_empty());
        assert!(
            error
                .0
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c))
        );
    }
}

#[test]
fn document_diagnostics_preserve_messages_and_syntax_reasons() {
    use crate::message::Message;
    let document = doc();
    let missing = File::new();
    for error in [
        document.save().unwrap_err(),
        document.reload().unwrap_err(),
        document.save_as(std::path::Path::new("/")).unwrap_err(),
        document.open(&missing.0).unwrap_err(),
        document
            .save_as(&missing.0.join("child.patch"))
            .unwrap_err(),
    ] {
        assert!(!error.en.is_empty());
        assert!(
            error
                .ja
                .chars()
                .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c))
        );
    }
    let invalid = "name='x'\n\nbroken=@";
    let reason = invalid
        .parse::<toml::Table>()
        .unwrap_err()
        .message()
        .replace(['\n', '\r'], " ");
    fs::write(&missing.0, invalid).unwrap();
    let error = document.open(&missing.0).unwrap_err();
    assert!(error.en.starts_with("line 3: invalid TOML:"));
    assert!(error.ja.starts_with("3 行目: TOML として読めません"));
    assert!(error.ja.contains(&format!("（{reason}）")));
    let state = crate::patch::StateText {
        patch: invalid.into(),
        baseline: invalid.into(),
        dirty: false,
        file: None,
    }
    .encode();
    assert_eq!(document.from_state(&state).unwrap_err(), error);
    let message =
        Message::new("changed English wording", "元の日本語").prefix("Context: ", "前置き: ");
    document.report(message.clone(), true);
    assert_eq!(document.snapshot().notice.unwrap().text, message);
}
