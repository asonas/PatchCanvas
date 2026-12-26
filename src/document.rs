use crate::{engine, message::Message, patch::Patch};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub patch: Arc<Patch>,
    pub preset: Option<usize>,
    pub revision: u64,
    pub reloaded: u64,
    pub dirty: bool,
    pub file: Option<PathBuf>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub disk_changed: bool,
    pub notice: Option<Notice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub text: Message,
    pub icon: Option<&'static str>,
    pub serial: u64,
}

impl Notice {
    pub fn localized(&self, language: &str) -> &str {
        self.text.get(language)
    }

    pub fn warning(text: Message) -> Self {
        let mut n = Self::error(text);
        n.icon = Some("warn");
        n
    }

    pub fn error(text: Message) -> Self {
        Self {
            text,
            icon: Some("torn"),
            serial: 0,
        }
    }
}

type Listener = Box<dyn Fn(&str) + Send>;

type Stamp = (SystemTime, u64);

struct Gesture {
    patch: Arc<Patch>,
    undo: Vec<Arc<Patch>>,
    redo: Vec<Arc<Patch>>,
}

struct Inner {
    patch: Arc<Patch>,
    clean: Arc<Patch>,
    file: Option<PathBuf>,
    undo: Vec<Arc<Patch>>,
    redo: Vec<Arc<Patch>>,
    gesture: usize,
    gesture_saved: bool,
    gesture_before: Option<Gesture>,
    disk_changed: bool,
    notice: Option<Notice>,
    serial: u64,
    reloaded: u64,
    stamp: Option<Stamp>,
    disk_text: Option<String>,
    pending: Option<String>,
    listeners: Vec<Listener>,
}

pub struct Document {
    inner: Mutex<Inner>,
    revision: AtomicU64,
    link: Arc<engine::Link>,
}

fn stamp(path: &Path) -> Option<Stamp> {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn dirty(s: &Inner) -> bool {
    *s.patch != *s.clean
}

fn state(s: &Inner) -> String {
    crate::patch::StateText {
        patch: s.patch.to_text(),
        baseline: s.clean.to_text(),
        dirty: dirty(s),
        file: s.file.as_ref().map(|p| p.to_string_lossy().into_owned()),
    }
    .encode()
}

impl Document {
    pub fn new(link: Arc<engine::Link>) -> Self {
        let patch = crate::presets::PRESETS[crate::presets::START].patch();
        link.open(&patch);
        Self {
            inner: Mutex::new(Inner {
                patch: patch.clone(),
                clean: patch,
                file: None,
                undo: vec![],
                redo: vec![],
                gesture: 0,
                gesture_saved: false,
                gesture_before: None,
                disk_changed: false,
                notice: None,
                serial: 0,
                reloaded: 0,
                stamp: None,
                disk_text: None,
                pending: None,
                listeners: vec![],
            }),
            revision: AtomicU64::new(1),
            link,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> Snapshot {
        let s = self.inner.lock().unwrap();
        Snapshot {
            reloaded: s.reloaded,
            patch: s.patch.clone(),
            preset: crate::presets::PRESETS
                .iter()
                .position(|p| *p.patch() == *s.clean),
            revision: self.revision(),
            dirty: dirty(&s),
            file: s.file.clone(),
            can_undo: !s.undo.is_empty(),
            can_redo: !s.redo.is_empty(),
            disk_changed: s.disk_changed,
            notice: s.notice.clone(),
        }
    }

    fn changed(&self, s: &Inner, content: bool) {
        if content {
            self.link.apply(&s.patch);
        }
        self.revision.fetch_add(1, Ordering::Release);
        let text = state(s);
        for f in &s.listeners {
            f(&text);
        }
    }

    fn history(s: &mut Inner) {
        if s.gesture == 0 || !s.gesture_saved {
            s.undo.push(s.patch.clone());
            if s.undo.len() > 200 {
                s.undo.remove(0);
            }
            s.gesture_saved = true;
        }
        s.redo.clear();
    }

    fn notice(s: &mut Inner, text: Message, error: bool) {
        s.serial += 1;
        s.notice = Some(Notice {
            text,
            icon: error.then_some("torn"),
            serial: s.serial,
        });
    }

    pub fn edit<R>(&self, f: impl FnOnce(&mut Patch) -> R) -> R {
        let mut s = self.inner.lock().unwrap();
        let mut patch = (*s.patch).clone();
        let result = f(&mut patch);
        for m in &mut patch.modules {
            for (p, v) in m.spec.params.iter().zip(&mut m.values) {
                *v = p.clamp(*v);
            }
        }
        if patch != *s.patch {
            Self::history(&mut s);
            s.patch = Arc::new(patch);
            self.changed(&s, true);
        }
        result
    }

    pub fn begin_gesture(&self) {
        let mut s = self.inner.lock().unwrap();
        if s.gesture == 0 {
            s.gesture_saved = false;
            s.gesture_before = Some(Gesture {
                patch: s.patch.clone(),
                undo: s.undo.clone(),
                redo: s.redo.clone(),
            });
        }
        s.gesture += 1;
    }

    pub fn end_gesture(&self) {
        let mut s = self.inner.lock().unwrap();
        s.gesture = s.gesture.saturating_sub(1);
        if s.gesture == 0 {
            if let Some(before) = s.gesture_before.take()
                && before.patch == s.patch
                && s.gesture_saved
            {
                s.undo = before.undo;
                s.redo = before.redo;
                self.changed(&s, false);
            }
            s.gesture_saved = false;
        }
    }

    pub fn cancel_gesture(&self) {
        let mut s = self.inner.lock().unwrap();
        if let Some(before) = s.gesture_before.take() {
            let changed = s.gesture_saved;
            let content = before.patch != s.patch;
            s.patch = before.patch;
            s.undo = before.undo;
            s.redo = before.redo;
            s.gesture = 0;
            s.gesture_saved = false;
            if changed || content {
                self.changed(&s, content);
            }
        }
    }

    pub fn undo(&self) -> bool {
        let mut s = self.inner.lock().unwrap();
        if let Some(p) = s.undo.pop() {
            let old = s.patch.clone();
            s.redo.push(old);
            s.patch = p;
            s.gesture_saved = false;
            self.changed(&s, true);
            true
        } else {
            false
        }
    }

    pub fn redo(&self) -> bool {
        let mut s = self.inner.lock().unwrap();
        if let Some(p) = s.redo.pop() {
            let old = s.patch.clone();
            s.undo.push(old);
            s.patch = p;
            s.gesture_saved = false;
            self.changed(&s, true);
            true
        } else {
            false
        }
    }

    pub fn open(&self, path: &Path) -> Result<(), Message> {
        let mut s = self.inner.lock().unwrap();
        let text = fs::read_to_string(path).map_err(Message::from)?;
        let patch = Arc::new(Patch::parse(&text).map_err(Message::from)?);
        s.patch = patch.clone();
        s.clean = patch;
        s.file = Some(path.into());
        s.undo.clear();
        s.redo.clear();
        s.gesture = 0;
        s.gesture_saved = false;
        s.gesture_before = None;
        s.disk_changed = false;
        s.notice = None;
        s.pending = None;
        s.stamp = stamp(path);
        s.disk_text = Some(text);
        self.link.open(&s.patch);
        self.changed(&s, false);
        Ok(())
    }

    pub fn preset(&self, index: usize) {
        let mut s = self.inner.lock().unwrap();
        s.patch = crate::presets::PRESETS[index].patch();
        s.clean = s.patch.clone();
        s.file = None;
        s.undo.clear();
        s.redo.clear();
        s.gesture = 0;
        s.gesture_saved = false;
        s.gesture_before = None;
        s.disk_changed = false;
        s.notice = None;
        s.pending = None;
        s.stamp = None;
        s.disk_text = None;
        self.link.open(&s.patch);
        self.changed(&s, false);
    }

    pub fn save(&self) -> Result<(), Message> {
        let mut s = self.inner.lock().unwrap();
        let path = s.file.clone().ok_or_else(|| {
            Message::new("no file to save to", "保存先のファイルが決まっていません")
        })?;
        self.write(&mut s, &path)
    }

    pub fn save_as(&self, path: &Path) -> Result<(), Message> {
        let mut s = self.inner.lock().unwrap();
        self.write(&mut s, path)
    }

    fn write(&self, s: &mut Inner, path: &Path) -> Result<(), Message> {
        use std::io::Write;
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let text = s.patch.to_text();
        let temp = path.with_file_name(format!(
            ".{}.{}.{}.tmp",
            path.file_name()
                .ok_or_else(|| Message::new("file name required", "ファイル名を指定してください"))?
                .to_string_lossy(),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temp, path)
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(temp);
            return Err(e.into());
        }
        s.file = Some(path.into());
        s.clean = s.patch.clone();
        s.disk_text = Some(text);
        s.stamp = stamp(path);
        s.pending = None;
        s.disk_changed = false;
        s.notice = None;
        self.changed(s, false);
        Ok(())
    }

    pub fn reload(&self) -> Result<(), Message> {
        let mut s = self.inner.lock().unwrap();
        let path = s
            .file
            .clone()
            .ok_or_else(|| Message::new("no file to reload", "読み込むファイルが未指定です"))?;
        let text = fs::read_to_string(&path).map_err(Message::from)?;
        let patch = Arc::new(Patch::parse(&text).map_err(Message::from)?);
        if patch != s.patch {
            Self::history(&mut s);
            s.patch = patch;
        }
        s.clean = s.patch.clone();
        s.disk_text = Some(text);
        s.stamp = stamp(&path);
        s.pending = None;
        s.disk_changed = false;
        s.notice = None;
        s.reloaded += 1;
        self.changed(&s, true);
        Ok(())
    }

    pub fn poll_file(&self) {
        let mut s = self.inner.lock().unwrap();
        let Some(path) = s.file.clone() else {
            return;
        };
        let current = stamp(&path);
        if current == s.stamp && s.pending.is_none() {
            return;
        }
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                let token = format!("read error: {e}");
                if s.pending.as_ref() == Some(&token) {
                    Self::notice(
                        &mut s,
                        Message::from(e).prefix("read error: ", "パッチを読み込めません: "),
                        true,
                    );
                    s.pending = None;
                    s.stamp = current;
                    self.changed(&s, false);
                } else {
                    s.pending = Some(token);
                }
                return;
            }
        };
        if s.disk_text.as_ref() == Some(&text) {
            s.stamp = current;
            s.pending = None;
            return;
        }
        match Patch::parse(&text) {
            Err(e) => {
                if s.pending.as_ref() == Some(&text) {
                    let notice = Notice::error(e.into());
                    Self::notice(&mut s, notice.text, true);
                    s.disk_changed = true;
                    s.disk_text = Some(text);
                    s.pending = None;
                    s.stamp = current;
                    self.changed(&s, false);
                } else {
                    s.pending = Some(text);
                }
            }
            Ok(patch) => {
                s.pending = None;
                s.stamp = current;
                s.disk_text = Some(text);
                if patch == *s.patch {
                    s.clean = s.patch.clone();
                    s.disk_changed = false;
                    s.notice = None;
                    self.changed(&s, false);
                    return;
                }
                if dirty(&s) {
                    s.disk_changed = true;
                    Self::notice(
                        &mut s,
                        Message::new(
                            "File changed on disk; reload it or keep your edits.",
                            "ファイルが外部で変更されました。読み直すか、このまま編集を続けられます。",
                        ),
                        false,
                    );
                    self.changed(&s, false);
                } else {
                    Self::history(&mut s);
                    s.patch = Arc::new(patch);
                    s.clean = s.patch.clone();
                    s.disk_changed = false;
                    s.reloaded += 1;
                    s.notice = None;
                    self.changed(&s, true);
                }
            }
        }
    }

    pub fn to_state(&self) -> String {
        state(&self.inner.lock().unwrap())
    }

    pub fn from_state(&self, text: &str) -> Result<(), Message> {
        let state = crate::patch::StateText::parse(text)?;
        let patch = Arc::new(Patch::parse(&state.patch).map_err(Message::from)?);
        let clean = if state.dirty {
            Arc::new(Patch::parse(&state.baseline).map_err(Message::from)?)
        } else {
            patch.clone()
        };
        let file = state.file.map(PathBuf::from);
        let disk_text = file.as_ref().and_then(|p| fs::read_to_string(p).ok());
        let disk_changed = file.is_some()
            && !disk_text
                .as_ref()
                .and_then(|t| Patch::parse(t).ok())
                .is_some_and(|p| p == *patch);
        let mut s = self.inner.lock().unwrap();
        s.patch = patch;
        s.clean = clean;
        s.file = file;
        s.stamp = s.file.as_ref().and_then(|p| stamp(p));
        s.disk_text = disk_text;
        s.disk_changed = disk_changed;
        s.pending = None;
        s.undo.clear();
        s.redo.clear();
        s.gesture = 0;
        s.gesture_saved = false;
        s.gesture_before = None;
        s.notice = None;
        if disk_changed {
            Self::notice(
                &mut s,
                Message::new(
                    "Restored patch differs from the file on disk.",
                    "復元したパッチはファイルの内容と異なります。",
                ),
                false,
            );
        }
        self.link.open(&s.patch);
        self.changed(&s, false);
        Ok(())
    }

    pub fn report(&self, text: Message, error: bool) {
        let mut s = self.inner.lock().unwrap();
        let notice = Notice::error(text);
        Self::notice(&mut s, notice.text, error);
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub fn on_change(&self, f: impl Fn(&str) + Send + 'static) {
        self.inner.lock().unwrap().listeners.push(Box::new(f));
    }
}
