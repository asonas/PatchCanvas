use super::*;
use crate::look::{
    paint::{Cord, Footer, Header, Painter, Press, Tile, area, route},
    palette::*,
    signs,
};

pub(super) fn meter_release(previous: f32, reading: f32, seconds: f32) -> f32 {
    reading.max(previous * 10.0f32.powf(-40.0 * seconds / 20.0))
}
fn meter_unit(v: f32) -> f64 {
    ((20.0 * v.max(0.000001).log10() + 60.0) / 60.0).clamp(0.0, 1.0) as f64
}
pub(super) fn level_label(level: f64) -> String {
    let rounded = format!("{level:.0}");
    format!("{} dB", if rounded == "-0" { "0" } else { &rounded })
}
pub(super) fn between(a: Point, b: Point) -> Rect {
    Rect::new(
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    )
}

impl Editor {
    pub(super) fn update_meters(&mut self, now: Duration) -> bool {
        let before = (self.peaks, self.bars, self.load);
        let dt = now.saturating_sub(self.meter_time).as_secs_f32();
        self.meter_time = now;
        let readings = self.shared.as_ref().map_or([0.0; 2], |s| s.meters.take());
        for (i, reading) in readings.into_iter().enumerate() {
            self.peaks[i] = reading.max(self.peaks[i] * (-dt * 0.8).exp());
            self.bars[i] = meter_release(self.bars[i], reading, dt);
        }
        self.load = self.shared.as_ref().map_or(0.0, |s| s.meters.load());
        before != (self.peaks, self.bars, self.load)
    }

    pub(super) fn paint(&mut self, screen: &mut Screen, ui: &Ui) {
        let Some(snap) = self.snapshot.clone() else {
            screen.dots.fill(FLOOR);
            return;
        };
        let patch = &snap.patch;
        let macros = std::array::from_fn(|i| ui.value(HOST_KEYS[i + 2]));
        let mut p = Painter {
            screen,
            time: self.live.time(),
            zoom: self.zoom as f64,
        };
        p.floor((self.pan.x as f64, self.pan.y as f64), &mut self.floor);
        self.hits.clear();
        let mut cables: Vec<_> = patch
            .cables
            .iter()
            .enumerate()
            .filter(|(_, c)| self.cable_visible(c))
            .collect();
        cables.sort_by_key(|(_, c)| self.cable.as_ref() == Some(c));
        for (i, c) in cables {
            if let Some((a, b)) = self.endpoints(patch, c) {
                let wave = |ago| self.live.wave(&c.from, ago);
                let m = patch.module(&c.from.module).unwrap();
                p.cable(
                    &route((a.x as i32, a.y as i32), (b.x as i32, b.y as i32), p.zoom),
                    &Cord {
                        signal: m.spec.outputs[c.from.port].signal,
                        wave: &wave,
                        closes_loop: self.feedback.get(i).copied().unwrap_or(false),
                        selected: self.cable.as_ref() == Some(c),
                    },
                );
            }
        }
        let hot_socket = self.port_hit(patch, self.pointer, self.port_radius(), None);
        let dragged = if let Some(Drag::Cable { fixed, .. }) = &self.drag {
            Some(fixed)
        } else {
            None
        };
        let target = dragged.and_then(|fixed| self.target(patch, fixed));
        let hot_module = self.body_hit(patch, self.pointer, false);
        for m in self.ordered(patch) {
            let b = self.place(m);
            let used = |output| {
                patch
                    .cables
                    .iter()
                    .filter(|c| self.cable_visible(c))
                    .fold(0, |mask, c| {
                        let port = if output { &c.from } else { &c.to };
                        mask | if port.module == m.id {
                            1 << port.port
                        } else {
                            0
                        }
                    })
            };
            let state = self.live.state(m, patch, &macros);
            p.tile(&Tile {
                place: b,
                spec: m.spec,
                values: &m.values,
                state: &state,
                used_in: used(false),
                used_out: used(true),
                hot: hot_module
                    .filter(|h| h.id == m.id)
                    .and_then(|_| self.param_hit(m, self.pointer)),
            });
            for output in [false, true] {
                let ports = if output {
                    m.spec.outputs
                } else {
                    m.spec.inputs
                };
                for (i, port) in ports.iter().enumerate() {
                    let socket = Socket {
                        port: Port {
                            module: m.id.clone(),
                            port: i,
                        },
                        output,
                    };
                    if hot_socket.as_ref() == Some(&socket)
                        || target.as_ref() == Some(&socket)
                        || dragged.is_some_and(|f| f.output != output)
                    {
                        let (x, y) = b.port(m.spec, output, i);
                        p.socket(x, y, port.signal, used(output) & (1 << i) != 0, true);
                    }
                }
            }
        }
        for id in &self.selected {
            if let Some(m) = patch.module(id) {
                let b = self.place(m);
                if self.last_selected.as_ref() == Some(id) {
                    let [copy, bin] = p.chosen(b);
                    self.hits.push(Hit {
                        rect: rect(copy),
                        action: Action::Duplicate,
                    });
                    self.hits.push(Hit {
                        rect: rect(bin),
                        action: Action::Delete,
                    });
                } else {
                    p.ants(b.selection());
                }
            }
        }
        if let Some(c) = &self.cable
            && let Some((a, b)) = self.endpoints(patch, c)
        {
            let r = route((a.x as i32, a.y as i32), (b.x as i32, b.y as i32), p.zoom);
            let (x, y) = r.dots[r.dots.len() / 2];
            let a = area(x - 9, y - 22, 19, 18);
            p.button("plug", a, Press::Rest, ICON);
            self.hits.push(Hit {
                rect: rect(a),
                action: Action::Disconnect(c.clone()),
            });
        }
        match &self.drag {
            Some(Drag::Cable { fixed, .. }) => {
                if let Some(a) = self.socket(patch, fixed) {
                    let b = target
                        .as_ref()
                        .and_then(|s| self.socket(patch, s))
                        .unwrap_or(self.pointer);
                    let (a, b) = if fixed.output { (a, b) } else { (b, a) };
                    let m = patch.module(&fixed.port.module).unwrap();
                    let ports = if fixed.output {
                        m.spec.outputs
                    } else {
                        m.spec.inputs
                    };
                    p.cable(
                        &route((a.x as i32, a.y as i32), (b.x as i32, b.y as i32), p.zoom),
                        &Cord {
                            signal: ports[fixed.port.port].signal,
                            wave: &|_| 1.0,
                            closes_loop: false,
                            selected: false,
                        },
                    );
                }
            }
            Some(Drag::Add { kind, start }) if (self.pointer - *start).length() >= 4.0 => p.ghost(
                spec(kind).unwrap(),
                self.pointer.x as f64,
                self.pointer.y as f64,
            ),
            Some(Drag::Marquee { start, .. }) => {
                let r = between(*start, self.pointer);
                p.ants(area(r.x as i32, r.y as i32, r.w as i32, r.h as i32));
            }
            _ => {}
        }
        if patch.modules.is_empty() {
            p.empty();
        }
        let shelf = p.shelf(None);
        let hot_shelf = shelf
            .iter()
            .find(|(_, a)| a.contains(self.pointer.x as f64, self.pointer.y as f64))
            .map(|(k, _)| *k);
        if hot_shelf.is_some() {
            p.shelf(hot_shelf);
        }
        for (kind, a) in shelf {
            self.hits.push(Hit {
                rect: rect(a),
                action: Action::Add(kind),
            });
        }
        let filename = snap
            .file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| patch.name.clone());
        let mut head = Header {
            name: &filename,
            level: self.bars.map(meter_unit),
            peaks: Some(self.peaks.map(meter_unit)),
            dirty: snap.dirty,
            disk: snap.disk_changed
                && snap
                    .notice
                    .as_ref()
                    .is_none_or(|n| self.kept_disk != Some(n.serial)),
            run: self.run,
            discard: self.confirm.is_some(),
            discard_open: self.confirm.is_some_and(|(open, _)| open),
            undo: snap.can_undo,
            redo: snap.can_redo,
            night: self.night,
            volume: ui.normalized("level"),
            load: self.load as f64,
            hot: None,
        };
        let header = p.header(&head);
        head.hot = header
            .iter()
            .find(|(_, a)| a.contains(self.pointer.x as f64, self.pointer.y as f64))
            .map(|(k, _)| *k);
        if head.hot.is_some() {
            p.header(&head);
        }
        let (knobs, _) = Footer::areas(p.screen.w, p.screen.h);
        for (i, a) in knobs.into_iter().enumerate() {
            self.hits.push(Hit {
                rect: rect(a),
                action: Action::Host(HOST_KEYS[i + 2], rect(a)),
            });
        }
        let mut status = self.status(patch, ui);
        for &(k, a) in &header {
            if a.contains(self.pointer.x as f64, self.pointer.y as f64) {
                status = (
                    k.name(self.night, false).into(),
                    self.header_name(k, ui).into(),
                    String::new(),
                );
            }
            self.hits.push(Hit {
                rect: rect(a),
                action: Self::header_action(k, a),
            });
        }
        let renamed = self.typing.as_ref().filter(|t| t.param.is_none());
        let (_, name) = p.footer(&Footer {
            macros,
            icon: (!status.0.is_empty()).then_some(&status.0),
            name: renamed.map_or(status.1.as_str(), |t| &t.text),
            value: &status.2,
            typed: renamed.map(|t| t.select_all),
        });
        if let Some(id) = &self.last_selected
            && patch.module(id).is_some()
        {
            self.hits.push(Hit {
                rect: rect(name),
                action: Action::Rename(id.clone()),
            });
        }
        if let Some(t) = self.typing.as_mut().filter(|t| t.param.is_none()) {
            t.rect = rect(name);
            p.text_caret(&t.text, t.caret, name, (5, 3), t.select_all);
        }
        self.paint_bubbles(&mut p, patch, ui);
        if let Some(t) = &self.typing {
            let g = Grid::of(ui);
            let x = t.rect.x as f64 + 6.0 + crate::look::art::width(&t.text[..t.caret]) as f64;
            ui.set_text_input(Some((g.points(x), g.points(t.rect.bottom() as f64))));
        }
        if let Some((id, i)) = &self.choices
            && let Some(m) = patch.module(id)
        {
            let b = self.place(m);
            let cell = b.cell(m.spec, *i);
            let cells = signs::cells(m.spec, &m.values);
            for (j, a) in p
                .choices(
                    cells[*i].choices,
                    cells[*i].selected,
                    cell.x + cell.w / 2,
                    b.b + 3,
                    crate::look::palette::group(m.spec.group).shade(2),
                )
                .into_iter()
                .enumerate()
            {
                self.hits.push(Hit {
                    rect: rect(a),
                    action: Action::Choice(id.clone(), *i, j),
                });
            }
        }
        let notice = self.notice.as_ref().or(snap.notice.as_ref()).filter(|n| {
            (self.notice.is_some() || n.error || !snap.disk_changed)
                && self.dismissed.as_ref() != Some(n)
        });
        if let Some(n) = notice {
            let lines = super::status::wrap(n.localized(ui.language()), p.screen.w - LEFT - 64);
            let a = p.slip(
                "torn",
                &lines.iter().map(String::as_str).collect::<Vec<_>>(),
                Ramp::Gate.shade(2),
            );
            self.hits.push(Hit {
                rect: rect(a),
                action: Action::Dismiss,
            });
        }
        if self.sheet {
            let a = p.sheet(self.standalone());
            for (icon, action, x) in [
                ("fit", Action::Zoom, a.x + a.w - 42),
                ("arrange", Action::Arrange, a.x + a.w - 21),
            ] {
                let b = area(x, a.y + a.h + 3, 19, 18);
                p.button(icon, b, Press::Rest, ICON);
                self.hits.push(Hit {
                    rect: rect(b),
                    action,
                });
            }
        }
    }

    fn paint_bubbles(&mut self, p: &mut Painter<'_>, patch: &Patch, ui: &Ui) {
        let value = if let Some(t) = &self.typing {
            t.param.map(|i| (t.id.clone(), i))
        } else if let Some(Drag::Value { id, param, .. }) = &self.drag {
            Some((id.clone(), *param))
        } else {
            self.body_hit(patch, self.pointer, false)
                .and_then(|m| self.param_hit(m, self.pointer).map(|i| (m.id.clone(), i)))
        };
        if let Some((id, i)) = value
            && self.choices.is_none()
            && let Some(m) = patch.module(&id)
        {
            let b = self.place(m);
            let cell = b.cell(m.spec, i);
            let typing = self.typing.as_ref().filter(|t| t.param.is_some());
            let text =
                typing.map_or_else(|| m.spec.params[i].display(m.values[i]), |t| t.text.clone());
            let a = p.bubble(
                &text,
                cell.x + cell.w / 2,
                b.b + 3,
                typing.is_some(),
                true,
                typing.is_some_and(|t| t.select_all),
            );
            if let Some(t) = self.typing.as_mut().filter(|t| t.param.is_some()) {
                t.rect = rect(a);
                p.text_caret(&t.text, t.caret, a, (5, 2), t.select_all);
            }
        }
        for h in &self.hits {
            if let Action::Host(key, _) = h.action
                && (h.rect.contains(self.pointer)
                    || matches!(&self.drag,Some(Drag::Host {key:k,..}) if *k==key))
            {
                let text = if key == "level" {
                    level_label(ui.value(key))
                } else {
                    format!("{:.2}", ui.value(key))
                };
                let below = key == "level";
                p.bubble(
                    &text,
                    h.rect.center().x as i32,
                    if below {
                        TOP + 3
                    } else {
                        p.screen.h - BOTTOM - 17
                    },
                    false,
                    below,
                    false,
                );
            }
        }
    }
}
