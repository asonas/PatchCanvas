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
            Some(Drag::Value { .. } | Drag::Host { .. }) => {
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
                Action::Host(..) => Cursor::ResizeVertical,
                _ => Cursor::Hand,
            };
        }
        if Self::canvas(ui).contains(self.pointer) {
            if let Some(snap) = &self.snapshot {
                if self
                    .port_hit(&snap.patch, self.pointer, self.port_radius(), None)
                    .is_some()
                {
                    return Cursor::Crosshair;
                }
                if let Some(module) = self.node_hit(&snap.patch, self.pointer) {
                    if self.param_hit(module, self.pointer).is_some() {
                        return Cursor::ResizeVertical;
                    }
                    return Cursor::Arrow;
                }
            }
            return Cursor::Grab;
        }
        Cursor::Arrow
    }

    fn host_set(key: &str, track: Rect, point: Point, ui: &Ui) {
        ui.set_normalized(key, ((point.x - track.x) / track.w).clamp(0.0, 1.0) as f64);
    }

    fn action(&mut self, a: Action, point: Point, _double: bool, ui: &Ui) {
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
                if key == "level" {
                    Self::host_set(key, track, point, ui);
                }
                self.drag = Some(Drag::Host {
                    key,
                    track,
                    last: point,
                    unit: ui.normalized(key),
                });
            }
            Action::Add(kind) => self.drag = Some(Drag::Add { kind, start: point }),
            Action::Rename(id) => {
                let r = self
                    .hits
                    .iter()
                    .find(|h| matches!(&h.action,Action::Rename(v) if v==&id))
                    .map_or(Rect::new(point.x, point.y, 130.0, 24.0), |h| h.rect);
                self.type_value(id, None, r, ui);
            }
            Action::Choice(id, i, choice) => {
                self.choices = None;
                s.document.edit(|p| p.set_value(&id, i, choice as f32));
            }
            Action::Disconnect(c) => {
                s.document.edit(|p| p.disconnect(&c));
            }
            Action::Duplicate => self.duplicate(),
            Action::Delete => self.delete(),
            Action::Arrange => {
                s.document.edit(layout::arrange);
            }
            Action::Theme => {
                self.night = !self.night;
                self.save_theme();
            }
            Action::Help => {
                self.sheet = true;
            }
            Action::Dismiss => {
                self.dismissed = self.notice.clone().or_else(|| s.document.snapshot().notice);
            }
            Action::Zoom => {
                let p = s.document.snapshot().patch;
                self.fit(&p, ui, false);
            }
        }
    }

    fn cancel(&mut self, ui: &Ui) {
        if self.typing.take().is_some() {
            ui.set_text_input(None);
        }
        if let Some(drag) = self.drag.take() {
            match drag {
                Drag::Nodes { .. } | Drag::Value { .. } => self.end_gesture(true),
                Drag::Host { key, .. } => ui.end(key),
                Drag::Marquee { base, .. } => self.selected = base,
                _ => {}
            }
        }
        self.confirm = None;
        self.choices = None;
        self.sheet = false;
    }

    fn press(&mut self, point: Point, button: Button, m: Modifiers, double: bool, ui: &Ui) {
        if self.sheet {
            self.sheet = false;
            return;
        }
        if let Some((id, i)) = self.choices.clone() {
            let choice = self
                .hits
                .iter()
                .rev()
                .find(|h| h.rect.contains(point))
                .and_then(|h| {
                    if let Action::Choice(a, b, c) = &h.action {
                        (a == &id && *b == i).then_some(*c)
                    } else {
                        None
                    }
                });
            self.choices = None;
            if let Some(c) = choice {
                self.action(Action::Choice(id, i, c), point, false, ui);
            }
            return;
        }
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
            let action = if matches!(action, Action::Save(_)) {
                Action::Save(m.shift)
            } else {
                action
            };
            self.action(action, point, double, ui);
            return;
        }
        self.confirm = None;
        if !c.contains(point) {
            return;
        }
        if let Some(socket) = self.port_hit(p, point, self.port_radius(), None) {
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
        let body = self.body_hit(p, point, false);
        let wire = if body.is_none() {
            self.cable_hit(p, point)
        } else {
            None
        };
        if let Some(c) = wire {
            self.cable = Some(c);
            self.selected.clear();
            return;
        }
        if let Some(module) = body.or_else(|| self.body_hit(p, point, true)) {
            if let Some(i) = self.param_hit(module, point) {
                let param = &module.spec.params[i];
                if double {
                    self.drag = None;
                    let b = self.place(module);
                    self.type_value(
                        module.id.clone(),
                        Some(i),
                        Rect::new(b.x as f32, b.b as f32 + 3.0, b.w as f32, 13.0),
                        ui,
                    );
                } else if matches!(param.kind, ParamKind::Choice(_)) {
                    self.choices = Some((module.id.clone(), i));
                } else {
                    self.begin_gesture();
                    self.drag = Some(Drag::Value {
                        id: module.id.clone(),
                        param: i,
                        last: point,
                        unit: param.to_unit(module.values[i]),
                        moved: false,
                    });
                }
                return;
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
            self.last_selected = if self.selected.contains(&module.id) {
                Some(module.id.clone())
            } else {
                self.selected.last().cloned()
            };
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
                    let d = (point - *start) * (2.0 / self.zoom);
                    if let Some(s) = &self.shared {
                        s.document.edit(|p| {
                            for (id, at) in original {
                                if let Some(m) = p.module_mut(id) {
                                    m.at = [
                                        ((at[0] + d.x) / 2.0).round() * 2.0,
                                        ((at[1] + d.y) / 2.0).round() * 2.0,
                                    ];
                                }
                            }
                        });
                    }
                }
            }
            Drag::Value {
                id,
                param,
                last,
                unit,
                moved,
            } => {
                let vertical = self
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.patch.module(id))
                    .is_some_and(|m| m.spec.kind == "sequencer");
                let d = (last.y - point.y + if vertical { 0.0 } else { point.x - last.x }) / 100.0
                    * if m.shift { 0.1 } else { 1.0 };
                *last = point;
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
            Drag::Host {
                key,
                track,
                last,
                unit,
            } => {
                if *key == "level" {
                    Self::host_set(key, *track, point, ui);
                } else {
                    *unit = (*unit + ((point.x - last.x + last.y - point.y) / 100.0) as f64)
                        .clamp(0.0, 1.0);
                    ui.set_normalized(key, *unit);
                }
                *last = point;
            }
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
            Drag::Nodes { .. } => self.end_gesture(false),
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
        self.changed = true;
        self.refresh(ui);
        if self.sheet {
            if let Input::Press { x, y, .. } = *event {
                let point = Point::new(x as f32, y as f32);
                let action = self
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.rect.contains(point))
                    .map(|h| h.action.clone());
                if let Some(action @ (Action::Zoom | Action::Arrange)) = action {
                    self.action(action, point, false, ui);
                }
                self.sheet = false;
            } else if matches!(
                event,
                Input::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            ) {
                self.sheet = false;
            }
            return true;
        }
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
                if matches!(self.drag, Some(Drag::Nodes { .. } | Drag::Value { .. })) {
                    self.drag = None;
                    self.end_gesture(false);
                }
                self.press(self.pointer, button, modifiers, true, ui);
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
                            self.last_selected = self.selected.last().cloned();
                            self.cable = None;
                        }
                        '0' if modifiers.ctrl => self.zoom_at(Self::canvas(ui).center(), 1.0),
                        'L' => self.action(Action::Arrange, self.pointer, false, ui),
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
