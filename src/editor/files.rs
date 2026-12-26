use super::*;

impl Editor {
    pub(super) fn begin_gesture(&mut self) {
        if let Some(s) = &self.shared {
            self.gesture_before = Some(s.document.snapshot().patch);
            s.document.begin_gesture();
        }
    }

    pub(super) fn end_gesture(&mut self, cancel: bool) {
        if self.gesture_before.take().is_some()
            && let Some(s) = &self.shared
        {
            if cancel {
                s.document.cancel_gesture();
            } else {
                s.document.end_gesture();
            }
        }
    }

    pub(super) fn receive_file(&mut self, ui: &Ui) {
        let answer = self
            .request
            .as_ref()
            .and_then(|(r, save, revision)| r.take().map(|a| (a, *save, *revision)));
        let Some((answer, save, revision)) = answer else {
            return;
        };
        self.request = None;
        if let Some(path) = answer
            && let Some(s) = &self.shared
        {
            if !save && s.document.revision() != revision {
                self.notice = Some(Notice::warning(crate::message::Message::new(
                    "Patch changed while choosing a file; open it again.",
                    "ファイルを選んでいる間にパッチが変わりました。もう一度開いてください。",
                )));
                return;
            }
            let result = if save {
                s.document.save_as(&path)
            } else {
                s.document.open(&path)
            };
            match result {
                Ok(()) => {
                    self.notice = None;
                    self.confirm = None;
                    if !save {
                        self.selected.clear();
                        self.cable = None;
                        self.fitted = false;
                    }
                }
                Err(e) => self.notice = Some(Notice::error(e)),
            }
        }
        self.refresh(ui);
    }

    pub(super) fn file(&mut self, save: bool, save_as: bool, ui: &Ui) {
        if self.request.is_some() {
            return;
        }
        let Some(s) = &self.shared else {
            return;
        };
        let snap = s.document.snapshot();
        if save && !save_as && snap.file.is_some() {
            match s.document.save() {
                Ok(()) => self.notice = None,
                Err(e) => self.notice = Some(Notice::error(e)),
            };
            return;
        }
        let dialog = if save {
            FileDialog::save(
                Self::message(ui, "Save patch", "パッチを保存"),
                &snap
                    .file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| format!("{}.patch", snap.patch.name)),
            )
        } else {
            FileDialog::open(Self::message(ui, "Open patch", "パッチを開く"))
        };
        self.request = Some((
            ui.file_dialog(dialog.filter(Self::message(ui, "Patch", "パッチ"), &["patch"])),
            save,
            snap.revision,
        ));
    }

    pub(super) fn destructive(&mut self, target: Confirm, ui: &Ui) {
        let Some(s) = self.shared.clone() else {
            return;
        };
        let snap = s.document.snapshot();
        if snap.dirty && self.confirm != Some((target, snap.revision)) {
            self.confirm = Some((target, snap.revision));
            return;
        }
        self.confirm = None;
        self.notice = None;
        if target == Confirm::Open {
            self.file(false, false, ui);
        } else if let Confirm::Preset(index) = target {
            s.document.preset(index);
            self.selected.clear();
            self.cable = None;
            self.last_selected = None;
            self.fit(&s.document.snapshot().patch, ui, false);
        } else {
            let patch = Patch {
                name: "untitled".into(),
                modules: vec![],
                cables: vec![],
            }
            .to_text();
            let state = crate::patch::StateText {
                patch: patch.clone(),
                baseline: patch,
                dirty: false,
                file: None,
            }
            .encode();
            if let Err(e) = s.document.from_state(&state) {
                self.notice = Some(Notice::error(e));
            }
            self.selected.clear();
            self.cable = None;
            self.last_selected = None;
            self.fitted = false;
        }
    }

    pub(super) fn type_value(&mut self, id: String, param: Option<usize>, rect: Rect, ui: &Ui) {
        let Some(m) = self.snapshot.as_ref().and_then(|s| s.patch.module(&id)) else {
            return;
        };
        let text = param.map_or_else(|| m.id.clone(), |i| m.spec.params[i].display(m.values[i]));
        let caret = text.len();
        self.typing = Some(Typing {
            id,
            param,
            text,
            caret,
            select_all: true,
            rect,
            spec: m.spec,
        });
        let g = Grid::of(ui);
        ui.set_text_input(Some((
            g.points(rect.x as f64 + 4.0),
            g.points(rect.bottom() as f64),
        )));
    }

    pub(super) fn commit_text(&mut self, ui: &Ui) -> bool {
        let Some(t) = self.typing.take() else {
            return true;
        };
        let Some(s) = &self.shared else {
            return false;
        };
        let result = if let Some(i) = t.param {
            let snap = s.document.snapshot();
            if let Some(m) = snap.patch.module(&t.id).filter(|m| m.spec == t.spec) {
                let spec = &m.spec.params[i];
                spec.parse(&t.text)
                    .ok_or_else(|| crate::message::value_error(spec, &t.text, spec.name))
                    .map(|value| {
                        s.document.edit(|p| p.set_value(&t.id, i, value));
                    })
            } else {
                Err(crate::message::Message::new(
                    "Module no longer exists",
                    "モジュールが見つかりません",
                ))
            }
        } else {
            let name = t.text.trim();
            let result = s.document.edit(|p| p.rename(&t.id, name));
            if result.is_ok() {
                for id in &mut self.selected {
                    if *id == t.id {
                        *id = name.into();
                    }
                }
                self.last_selected = Some(name.into());
            }
            result
        };
        ui.set_text_input(None);
        match result {
            Ok(()) => {
                self.notice = None;
                true
            }
            Err(e) => {
                self.notice = Some(Notice::warning(e));
                false
            }
        }
    }

    pub(super) fn text_key(&mut self, key: Key, m: Modifiers, ui: &Ui) {
        if key == Key::Enter {
            self.commit_text(ui);
            return;
        }
        if key == Key::Escape {
            self.typing = None;
            ui.set_text_input(None);
            return;
        }
        let Some(t) = &mut self.typing else {
            return;
        };
        if m.ctrl && key == Key::Character('A') {
            t.select_all = true;
            return;
        }
        match key {
            Key::Backspace | Key::Delete => {
                if t.select_all {
                    t.text.clear();
                    t.caret = 0;
                    t.select_all = false;
                } else if key == Key::Backspace && t.caret > 0 {
                    let prev = t.text[..t.caret]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i);
                    t.text.replace_range(prev..t.caret, "");
                    t.caret = prev;
                } else if key == Key::Delete && t.caret < t.text.len() {
                    let next = t.caret + t.text[t.caret..].chars().next().unwrap().len_utf8();
                    t.text.replace_range(t.caret..next, "");
                }
            }
            Key::Home => {
                t.caret = 0;
                t.select_all = false;
            }
            Key::End => {
                t.caret = t.text.len();
                t.select_all = false;
            }
            Key::Left => {
                t.caret = t.text[..t.caret]
                    .char_indices()
                    .last()
                    .map_or(0, |(i, _)| i);
                t.select_all = false;
            }
            Key::Right => {
                if t.caret < t.text.len() {
                    t.caret += t.text[t.caret..].chars().next().unwrap().len_utf8();
                }
                t.select_all = false;
            }
            _ => {}
        }
    }

    pub(super) fn delete(&mut self) {
        if let Some(s) = &self.shared {
            let cable = self.cable.take();
            s.document.edit(|p| {
                p.remove(&self.selected);
                if let Some(c) = cable {
                    p.disconnect(&c);
                }
            });
            self.selected.clear();
        }
    }

    pub(super) fn duplicate(&mut self) {
        if let Some(s) = &self.shared {
            self.selected = s.document.edit(|p| p.duplicate(&self.selected));
            self.last_selected = self.selected.last().cloned();
            self.cable = None;
        }
    }
}
