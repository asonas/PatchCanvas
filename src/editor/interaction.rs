use super::*;

impl Editor {
    fn cursor(&self, ui: &Ui) -> Cursor {
        if self
            .typing
            .as_ref()
            .is_some_and(|t| t.rect.contains(self.pointer))
        {
            return Cursor::Text;
        }
        match self.drag {
            Some(Drag::Pan { .. }) => return Cursor::Grabbing,
            Some(Drag::Value { .. } | Drag::Slider { .. } | Drag::Host { .. }) => {
                return Cursor::ResizeVertical;
            }
            Some(Drag::Cable { .. }) => return Cursor::Crosshair,
            Some(_) => return Cursor::Move,
            None => {}
        }
        if let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(self.pointer))
        {
            return match hit.action {
                Action::Value(..) | Action::Slider(..) | Action::Host(..) => Cursor::ResizeVertical,
                _ => Cursor::Hand,
            };
        }
        if Self::canvas(ui).contains(self.pointer) {
            if let Some(snap) = &self.snapshot {
                if self
                    .port_hit(&snap.patch, self.pointer, 10.0, None)
                    .is_some()
                {
                    return Cursor::Crosshair;
                }
                if let Some(module) = self.node_hit(&snap.patch, self.pointer) {
                    let local = self.world(self.pointer) - Point::new(module.at[0], module.at[1]);
                    if module.spec.params.iter().enumerate().any(|(i, _)| {
                        let y = layout::param_y(i);
                        local.x > layout::WIDTH - 85.0 && local.y >= y - 10.0 && local.y < y + 4.0
                    }) {
                        return Cursor::ResizeVertical;
                    }
                    return Cursor::Arrow;
                }
            }
            return Cursor::Grab;
        }
        Cursor::Arrow
    }

    fn begin_gesture(&mut self) {
        if let Some(s) = &self.shared {
            self.gesture_before = Some(s.document.snapshot().patch);
            s.document.begin_gesture();
        }
    }

    fn end_gesture(&mut self, cancel: bool) {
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
                self.notice = Some(Notice::new(
                    "Patch changed while choosing a file; open it again.",
                    "ファイルを選んでいる間にパッチが変わりました。もう一度開いてください。",
                    false,
                ));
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
                        self.right_scroll = 0.0;
                    }
                }
                Err(e) => self.notice = Some(Notice::error(e)),
            }
        }
        self.refresh(ui);
    }

    fn file(&mut self, save: bool, save_as: bool, ui: &Ui) {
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

    fn destructive(&mut self, open: bool, ui: &Ui) {
        let Some(s) = self.shared.clone() else {
            return;
        };
        let snap = s.document.snapshot();
        if snap.dirty && self.confirm != Some((open, snap.revision)) {
            self.confirm = Some((open, snap.revision));
            self.notice = Some(Notice::new(
                "Press again to discard changes.",
                "もう一度押すと変更を捨てる",
                false,
            ));
            return;
        }
        self.confirm = None;
        self.notice = None;
        if open {
            self.file(false, false, ui);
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
            self.right_scroll = 0.0;
        }
    }

    fn type_value(
        &mut self,
        id: String,
        param: Option<usize>,
        rect: Rect,
        inspector: bool,
        ui: &Ui,
    ) {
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
            inspector,
            spec: m.spec,
        });
        ui.set_text_input(Some((rect.x as f64 + 4.0, rect.bottom() as f64)));
    }

    fn commit_text(&mut self, ui: &Ui) -> bool {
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
                self.notice = Some(Notice::error(e));
                false
            }
        }
    }

    fn text_key(&mut self, key: Key, m: Modifiers, ui: &Ui) {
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

    fn delete(&mut self) {
        if let Some(s) = &self.shared {
            let cable = self.cable.take();
            s.document.edit(|p| {
                p.remove(&self.selected);
                if let Some(c) = cable {
                    p.disconnect(&c);
                }
            });
            self.selected.clear();
            self.right_scroll = 0.0;
        }
    }

    fn duplicate(&mut self) {
        if let Some(s) = &self.shared {
            self.selected = s.document.edit(|p| p.duplicate(&self.selected));
            self.last_selected = self.selected.last().cloned();
            self.cable = None;
        }
    }

    fn host_set(key: &str, track: Rect, point: Point, ui: &Ui) {
        ui.set_normalized(key, ((point.x - track.x) / track.w).clamp(0.0, 1.0) as f64);
    }

    fn action(&mut self, a: Action, point: Point, double: bool, ui: &Ui) {
        let Some(s) = self.shared.clone() else {
            return;
        };
        if !matches!(a, Action::New | Action::Open) {
            self.confirm = None;
        }
        match a {
            Action::New => self.destructive(false, ui),
            Action::Open => self.destructive(true, ui),
            Action::Save(as_new) => self.file(true, as_new, ui),
            Action::Undo => {
                s.document.undo();
            }
            Action::Redo => {
                s.document.redo();
            }
            Action::Reload => match s.document.reload() {
                Ok(()) => self.notice = None,
                Err(e) => self.notice = Some(Notice::error(e)),
            },
            Action::Keep => {
                self.kept_disk = Some(
                    s.document
                        .snapshot()
                        .notice
                        .as_ref()
                        .map_or(0, |n| n.serial),
                );
                self.notice = None;
            }
            Action::Run => {
                ui.begin("run");
                ui.set("run", if ui.value("run") >= 0.5 { 0.0 } else { 1.0 });
                ui.end("run");
            }
            Action::Host(key, track) => {
                ui.begin(key);
                Self::host_set(key, track, point, ui);
                self.drag = Some(Drag::Host { key, track });
            }
            Action::Add(kind) => self.drag = Some(Drag::Add { kind, start: point }),
            Action::Rename(id) => {
                let r = self
                    .hits
                    .iter()
                    .find(|h| matches!(&h.action,Action::Rename(v) if v==&id))
                    .map_or(Rect::new(point.x, point.y, 130.0, 24.0), |h| h.rect);
                self.type_value(id, None, r, true, ui);
            }
            Action::Value(id, param) => {
                let r = self
                    .hits
                    .iter()
                    .find(|h| matches!(&h.action,Action::Value(v,i) if v==&id&&*i==param))
                    .map_or(Rect::new(point.x - 60.0, point.y - 8.0, 90.0, 23.0), |h| {
                        h.rect
                    });
                self.type_value(id, Some(param), r, true, ui);
            }
            Action::Slider(id, param, track) => {
                if double {
                    let snap = s.document.snapshot();
                    if let Some(m) = snap.patch.module(&id) {
                        s.document
                            .edit(|p| p.set_value(&id, param, m.spec.params[param].default));
                    }
                } else {
                    self.begin_gesture();
                    self.set_slider(&id, param, track, point);
                    self.drag = Some(Drag::Slider { id, param, track });
                }
            }
            Action::Choice(id, i, choice) => {
                s.document.edit(|p| p.set_value(&id, i, choice as f32));
            }
            Action::Disconnect(c) => {
                s.document.edit(|p| p.disconnect(&c));
            }
            Action::Duplicate => self.duplicate(),
            Action::Delete => self.delete(),
            Action::Zoom => {
                let p = s.document.snapshot().patch;
                if (self.zoom - 1.0).abs() < 0.001 {
                    self.fit(&p, ui, false);
                } else {
                    self.zoom_at(Self::canvas(ui).center(), 1.0);
                }
            }
        }
    }

    fn set_slider(&self, id: &str, param: usize, track: Rect, point: Point) {
        if let Some(s) = &self.shared {
            let snap = s.document.snapshot();
            if let Some(m) = snap.patch.module(id)
                && let Some(spec) = m.spec.params.get(param)
            {
                let v = spec.from_unit((point.x - track.x) / track.w);
                s.document.edit(|p| p.set_value(id, param, v));
            }
        }
    }

    fn cancel(&mut self, ui: &Ui) {
        if self.typing.take().is_some() {
            ui.set_text_input(None);
        }
        if let Some(drag) = self.drag.take() {
            match drag {
                Drag::Nodes { .. } | Drag::Value { .. } | Drag::Slider { .. } => {
                    self.end_gesture(true)
                }
                Drag::Host { key, .. } => ui.end(key),
                Drag::Marquee { base, .. } => self.selected = base,
                _ => {}
            }
        }
        self.confirm = None;
    }

    fn press(&mut self, point: Point, button: Button, m: Modifiers, double: bool, ui: &Ui) {
        if self.typing.is_some() {
            if self.typing.as_ref().unwrap().rect.contains(point) {
                return;
            }
            self.commit_text(ui);
        }
        let c = Self::canvas(ui);
        if button == Button::Middle {
            self.cancel(ui);
            self.drag = Some(Drag::Pan {
                start: point,
                pan: self.pan,
                button,
            });
            return;
        }
        if button != Button::Left {
            return;
        }
        let Some(snap) = self.snapshot.clone() else {
            return;
        };
        let p = &snap.patch;
        if let Some(action) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(point))
            .map(|h| h.action.clone())
        {
            if double && matches!(action, Action::Add(_) | Action::Run | Action::Choice(..)) {
                return;
            }
            self.action(action, point, double, ui);
            return;
        }
        self.confirm = None;
        if !c.contains(point) {
            return;
        }
        if let Some(socket) = self.port_hit(p, point, 10.0, None) {
            if double {
                return;
            }
            let removed = if !socket.output {
                p.cables.iter().find(|c| c.to == socket.port).cloned()
            } else {
                None
            };
            let fixed = if let Some(c) = &removed {
                Socket {
                    port: c.from.clone(),
                    output: true,
                }
            } else {
                socket
            };
            self.drag = Some(Drag::Cable { fixed, removed });
            return;
        }
        if let Some(module) = self.node_hit(p, point) {
            let local = self.world(point) - Point::new(module.at[0], module.at[1]);
            for (i, param) in module.spec.params.iter().enumerate() {
                let y = layout::param_y(i);
                if local.x > layout::WIDTH - 85.0 && local.y >= y - 10.0 && local.y < y + 4.0 {
                    if double {
                        self.drag = None;
                        let r = Rect::new(
                            self.screen(Point::new(
                                module.at[0] + layout::WIDTH - 94.0,
                                module.at[1] + y - 12.0,
                            ))
                            .x,
                            point.y - 10.0,
                            94.0 * self.zoom.max(0.8),
                            24.0,
                        );
                        self.type_value(module.id.clone(), Some(i), r, false, ui);
                        return;
                    }
                    self.begin_gesture();
                    self.drag = Some(Drag::Value {
                        id: module.id.clone(),
                        param: i,
                        last_y: point.y,
                        unit: param.to_unit(module.values[i]),
                        moved: false,
                    });
                    return;
                }
            }
            if double {
                return;
            }
            self.cable = None;
            if m.shift || m.ctrl {
                if self.selected.contains(&module.id) {
                    self.selected.retain(|id| id != &module.id);
                } else {
                    self.selected.push(module.id.clone());
                }
            } else if !self.selected.contains(&module.id) {
                self.selected = vec![module.id.clone()];
            }
            self.last_selected = Some(module.id.clone());
            self.right_scroll = 0.0;
            let original = p
                .modules
                .iter()
                .filter(|m| self.selected.contains(&m.id))
                .map(|m| (m.id.clone(), m.at))
                .collect();
            self.begin_gesture();
            self.drag = Some(Drag::Nodes {
                start: point,
                original,
                moved: false,
            });
            return;
        }
        if double {
            return;
        }
        if !m.shift {
            for cable in p.cables.iter().rev() {
                let Some((a, b)) = super::paint::endpoints(p, cable) else {
                    continue;
                };
                let curve = curve(self.screen(a), self.screen(b));
                let steps = ((b - a).length() * self.zoom / 4.0)
                    .ceil()
                    .clamp(32.0, 2048.0) as usize;
                let mut prev = curve[0];
                for i in 1..=steps {
                    let next = bezier(curve, i as f32 / steps as f32);
                    let v = next - prev;
                    let t = ((point - prev).dot(v) / v.dot(v).max(0.001)).clamp(0.0, 1.0);
                    if (point - prev.lerp(next, t)).length() <= 5.0 {
                        self.cable = Some(cable.clone());
                        self.selected.clear();
                        return;
                    }
                    prev = next;
                }
            }
        }
        self.cable = None;
        if m.shift {
            self.drag = Some(Drag::Marquee {
                start: point,
                base: self.selected.clone(),
            });
        } else {
            self.selected.clear();
            self.drag = Some(Drag::Pan {
                start: point,
                pan: self.pan,
                button,
            });
        }
    }

    fn motion(&mut self, point: Point, m: Modifiers, ui: &Ui) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        match &mut drag {
            Drag::Pan { start, pan, .. } => self.pan = *pan + point - *start,
            Drag::Nodes {
                start,
                original,
                moved,
            } => {
                if (point - *start).length() > 2.0 {
                    *moved = true;
                }
                if *moved {
                    let d = (point - *start) * (1.0 / self.zoom);
                    if let Some(s) = &self.shared {
                        s.document.edit(|p| {
                            for (id, at) in original {
                                if let Some(m) = p.module_mut(id) {
                                    m.at = [at[0] + d.x, at[1] + d.y];
                                }
                            }
                        });
                    }
                }
            }
            Drag::Value {
                id,
                param,
                last_y,
                unit,
                moved,
            } => {
                let d = (*last_y - point.y) / 200.0 * if m.shift { 0.1 } else { 1.0 };
                *last_y = point.y;
                if d.abs() > 0.0 {
                    *moved = true;
                    *unit = (*unit + d).clamp(0.0, 1.0);
                }
                if *moved && let Some(s) = &self.shared {
                    let snap = s.document.snapshot();
                    if let Some(module) = snap.patch.module(id)
                        && let Some(spec) = module.spec.params.get(*param)
                    {
                        let value = spec.from_unit(*unit);
                        s.document.edit(|p| p.set_value(id, *param, value));
                    }
                }
            }
            Drag::Slider { id, param, track } => self.set_slider(id, *param, *track, point),
            Drag::Host { key, track } => Self::host_set(key, *track, point, ui),
            Drag::Marquee { start, base } => {
                self.selected = base.clone();
                let rect = super::paint::between(self.world(*start), self.world(point));
                if let Some(s) = &self.snapshot {
                    for module in &s.patch.modules {
                        if !node_rect(module).intersect(&rect).is_empty()
                            && !self.selected.contains(&module.id)
                        {
                            self.selected.push(module.id.clone());
                        }
                    }
                }
                self.last_selected = self.selected.last().cloned();
            }
            _ => {}
        }
        self.drag = Some(drag);
    }

    fn release(&mut self, point: Point, button: Button, ui: &Ui) {
        let expected = match &self.drag {
            Some(Drag::Pan { button, .. }) => *button,
            _ => Button::Left,
        };
        if button != expected {
            return;
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        let Some(s) = self.shared.clone() else {
            return;
        };
        match drag {
            Drag::Nodes { .. } | Drag::Slider { .. } => self.end_gesture(false),
            Drag::Value {
                id, param, moved, ..
            } => {
                if !moved {
                    let snap = s.document.snapshot();
                    if let Some(module) = snap.patch.module(&id)
                        && let ParamKind::Choice(choices) = module.spec.params[param].kind
                    {
                        let value = (module.values[param] + 1.0) % (choices.len() as f32);
                        s.document.edit(|p| p.set_value(&id, param, value));
                    }
                }
                self.end_gesture(false);
            }
            Drag::Host { key, .. } => ui.end(key),
            Drag::Cable { fixed, removed } => {
                let patch = s.document.snapshot().patch;
                let target = if Self::canvas(ui).contains(point) {
                    self.target(&patch, &fixed)
                } else {
                    None
                };
                let invalid = self
                    .port_hit(&patch, point, 10.0, None)
                    .is_some_and(|v| v.output == fixed.output);
                if invalid {
                    return;
                }
                s.document.edit(|p| {
                    if let Some(c) = removed {
                        p.disconnect(&c);
                    }
                    if let Some(target) = target {
                        let (from, to) = if fixed.output {
                            (fixed.port, target.port)
                        } else {
                            (target.port, fixed.port)
                        };
                        if let Err(e) = p.connect(from, to) {
                            self.notice = Some(Notice::error(e.0));
                        }
                    }
                });
            }
            Drag::Add { kind, start } => {
                if (point - start).length() < 4.0 {
                    self.add(kind, self.world(Self::canvas(ui).center()), ui);
                } else if Self::canvas(ui).contains(point) {
                    self.add(kind, self.world(point), ui);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle(&mut self, event: &Input, ui: &Ui) -> bool {
        self.refresh(ui);
        if self.shared.is_none() {
            return false;
        }
        match *event {
            Input::Press {
                x,
                y,
                button,
                modifiers,
            } => {
                self.pointer = Point::new(x as f32, y as f32);
                self.press(self.pointer, button, modifiers, false, ui);
            }
            Input::DoubleClick {
                x,
                y,
                button,
                modifiers,
            } => {
                self.pointer = Point::new(x as f32, y as f32);
                if matches!(
                    self.drag,
                    Some(Drag::Nodes { .. } | Drag::Value { .. } | Drag::Slider { .. })
                ) {
                    self.drag = None;
                    self.end_gesture(false);
                }
                if self.typing.as_ref().is_some_and(|t| {
                    t.inspector && t.param.is_some() && t.rect.contains(self.pointer)
                }) {
                    let t = self.typing.take().unwrap();
                    let param = t.param.unwrap();
                    if let Some(s) = &self.shared {
                        let snap = s.document.snapshot();
                        if let Some(m) = snap.patch.module(&t.id).filter(|m| m.spec == t.spec) {
                            s.document
                                .edit(|p| p.set_value(&t.id, param, m.spec.params[param].default));
                        }
                    }
                    ui.set_text_input(None);
                } else {
                    self.press(self.pointer, button, modifiers, true, ui);
                }
            }
            Input::Move { x, y, modifiers } => {
                self.pointer = Point::new(x as f32, y as f32);
                self.motion(self.pointer, modifiers, ui);
            }
            Input::Release { x, y, button, .. } => {
                self.pointer = Point::new(x as f32, y as f32);
                self.release(self.pointer, button, ui);
            }
            Input::Wheel {
                x,
                y,
                delta,
                delta_x,
                modifiers,
            } => {
                self.confirm = None;
                let point = Point::new(x as f32, y as f32);
                let c = Self::canvas(ui);
                if c.contains(point) {
                    if modifiers.ctrl {
                        self.zoom_at(point, self.zoom * 1.1f32.powf(delta as f32));
                    } else {
                        self.pan = self.pan
                            + Point::new(
                                delta_x as f32 * SCROLL_POINTS,
                                delta as f32 * SCROLL_POINTS,
                            );
                    }
                } else if x < c.x as f64 {
                    self.left_scroll = (self.left_scroll - delta as f32 * SCROLL_POINTS).clamp(
                        0.0,
                        (self.left_height - (ui.height() as f32 - 176.0)).max(0.0),
                    );
                } else {
                    self.right_scroll = (self.right_scroll - delta as f32 * SCROLL_POINTS)
                        .clamp(0.0, (self.right_height - c.h).max(0.0));
                }
            }
            Input::Key {
                key,
                pressed: true,
                modifiers,
                repeat,
            } => {
                if self.typing.is_none() && modifiers.ctrl && key == Key::Character('O') && repeat {
                    return false;
                }
                if self.typing.is_none() && !(modifiers.ctrl && key == Key::Character('O')) {
                    self.confirm = None;
                }
                if self.typing.is_some() {
                    self.text_key(key, modifiers, ui);
                } else if key == Key::Escape {
                    self.cancel(ui);
                } else if !self.wants_key(key, modifiers) {
                    return false;
                } else if matches!(key, Key::Delete | Key::Backspace) {
                    self.delete();
                } else if key == Key::Space {
                    if !repeat {
                        self.action(Action::Run, self.pointer, false, ui);
                    }
                } else if let Key::Character(c) = key {
                    match c {
                        'Z' if modifiers.ctrl => {
                            let editing = self.gesture_before.is_some();
                            self.cancel(ui);
                            let d = &self.shared.as_ref().unwrap().document;
                            if !editing && modifiers.shift {
                                d.redo();
                            } else if !editing {
                                d.undo();
                            }
                        }
                        'S' if modifiers.ctrl => self.file(true, modifiers.shift, ui),
                        'O' if modifiers.ctrl => self.destructive(true, ui),
                        'D' if modifiers.ctrl => self.duplicate(),
                        'A' if modifiers.ctrl => {
                            self.selected = self
                                .snapshot
                                .as_ref()
                                .unwrap()
                                .patch
                                .modules
                                .iter()
                                .map(|m| m.id.clone())
                                .collect();
                            self.cable = None;
                        }
                        '0' if modifiers.ctrl => self.zoom_at(Self::canvas(ui).center(), 1.0),
                        'F' => {
                            let p = self.snapshot.as_ref().unwrap().patch.clone();
                            self.fit(&p, ui, false);
                        }
                        _ => {}
                    }
                }
            }
            Input::Char(c) => {
                if let Some(t) = &mut self.typing {
                    if !c.is_control() {
                        if t.select_all {
                            t.text.clear();
                            t.caret = 0;
                            t.select_all = false;
                        }
                        t.text.insert(t.caret, c);
                        t.caret += c.len_utf8();
                    }
                } else {
                    return false;
                }
            }
            Input::Focus(false) => self.cancel(ui),
            Input::Leave => self.pointer = Point::new(-1.0, -1.0),
            _ => return false,
        }
        self.refresh(ui);
        ui.set_cursor(self.cursor(ui));
        true
    }
}
