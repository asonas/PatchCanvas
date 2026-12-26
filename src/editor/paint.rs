use super::*;
use crate::look::{
    paint::{Cord, Footer, Header, Painter, Press, Tile, area, route},
    palette::*,
    signs,
};

pub(super) fn meter_release(previous: f32, reading: f32, seconds: f32) -> f32 {
    meter_floor(reading.max(previous * 10.0f32.powf(-40.0 * seconds / 20.0)))
}
fn meter_floor(v: f32) -> f32 {
    if v < 0.001 { 0.0 } else { v }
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
            self.peaks[i] = meter_floor(reading.max(self.peaks[i] * (-dt * 0.8).exp()));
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
        let in_canvas = self.canvas(ui).contains(self.pointer);
        let hot_socket = in_canvas
            .then(|| self.port_hit(patch, self.pointer, self.port_radius(), None))
            .flatten();
        let dragged = if let Some(Drag::Cable { fixed, .. }) = &self.drag {
            Some(fixed)
        } else {
            None
        };
        let target = dragged.and_then(|fixed| self.target(patch, fixed));
        let hot_module = in_canvas
            .then(|| self.body_hit(patch, self.pointer, false))
            .flatten();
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
                    let buttons = fit_actions(b.actions(), rect(b.selection()), self.canvas(ui));
                    p.chosen(b, buttons);
                    let Some([copy, bin]) = buttons else {
                        continue;
                    };
                    self.hits.push(Hit {
                        rect: rect(copy),
                        action: Action::Duplicate,
                    });
                    self.hits.push(Hit {
                        rect: rect(bin),
                        action: Action::Delete,
                    });
                } else {
                    p.chosen(b, None);
                }
            }
        }
        if let Some(c) = &self.cable
            && let Some((a, b)) = self.endpoints(patch, c)
        {
            let r = route((a.x as i32, a.y as i32), (b.x as i32, b.y as i32), p.zoom);
            let visible: Vec<_> = r
                .dots
                .iter()
                .copied()
                .filter(|&(x, y)| self.canvas(ui).contains(Point::new(x as f32, y as f32)))
                .collect();
            if !visible.is_empty() {
                let (x, y) = if visible.len() == r.dots.len() {
                    r.dots[r.dots.len() / 2]
                } else {
                    visible[visible.len() / 2]
                };
                let a = fit_actions(
                    [area(x - 9, y - 22, 19, 18)],
                    self.canvas(ui),
                    self.canvas(ui),
                )
                .unwrap()[0];
                p.button("plug", a, Press::Rest, ICON);
                self.hits.push(Hit {
                    rect: rect(a),
                    action: Action::Disconnect(c.clone()),
                });
            }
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
                    let free = if fixed.output { b } else { a };
                    p.socket(
                        free.x as i32,
                        free.y as i32,
                        ports[fixed.port.port].signal,
                        true,
                        false,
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
            p.empty_below(self.canvas(ui).y as i32);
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
        let bin = self.confirm.and_then(|(target, _)| {
            if let Confirm::Preset(i) = target {
                Some(i)
            } else {
                None
            }
        });
        let hot_preset = self
            .drawer
            .then(|| {
                (0..11).find(|&i| {
                    crate::look::paint::drawer_cell(p.screen.w, i)
                        .contains(self.pointer.x as f64, self.pointer.y as f64)
                })
            })
            .flatten();
        if self.drawer {
            let bounce = if self.run {
                ((meter_unit(self.bars[0].max(self.bars[1])) - 0.5) * 2.5).clamp(0., 1.)
            } else {
                0.
            };
            for (i, a) in p
                .drawer(hot_preset, snap.preset, bounce, bin)
                .into_iter()
                .enumerate()
            {
                self.hits.push(Hit {
                    rect: rect(a),
                    action: Action::Preset(i),
                });
            }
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
            peaks: self.run.then(|| self.peaks.map(meter_unit)),
            dirty: snap.dirty,
            drawer: self.drawer,
            fresh: self.fresh.is_some(),
            disk: snap.disk_changed
                && snap
                    .notice
                    .as_ref()
                    .is_none_or(|n| self.kept_disk != Some(n.serial)),
            run: self.run,
            discard: self.discard(),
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
        if self.typing.is_none()
            && let Some(i) = hot_preset.or(bin)
        {
            let name = crate::presets::PRESETS[i].name;
            status = (
                if bin == Some(i) { "bin" } else { "drawer" }.into(),
                Self::message(ui, name.en, name.ja).into(),
                String::new(),
            );
        }
        for &(k, a) in &header {
            if self.typing.is_none() && a.contains(self.pointer.x as f64, self.pointer.y as f64) {
                status = (
                    k.name(self.night, self.discard() == Some(k)).into(),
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
        let notice = self
            .notice
            .as_ref()
            .or(snap.notice.as_ref())
            .filter(|n| self.dismissed.as_ref() != Some(n))
            .and_then(|n| n.icon.map(|icon| (n, icon)));
        if let Some((n, icon)) = notice {
            let lines = super::status::wrap(n.localized(ui.language()), p.screen.w - LEFT - 64);
            let a = p.slip(
                icon,
                &lines.iter().map(String::as_str).collect::<Vec<_>>(),
                Ramp::Gate.shade(2),
            );
            self.hits.push(Hit {
                rect: rect(a),
                action: Action::Dismiss,
            });
        }
        if self.sheet {
            p.sheet(self.standalone());
        }
    }

    fn paint_bubbles(&mut self, p: &mut Painter<'_>, patch: &Patch, ui: &Ui) {
        let value = if let Some(t) = &self.typing {
            t.param.map(|i| (t.id.clone(), i))
        } else if let Some(Drag::Value { id, param, .. }) = &self.drag {
            Some((id.clone(), *param))
        } else {
            self.canvas(ui)
                .contains(self.pointer)
                .then(|| self.body_hit(patch, self.pointer, false))
                .flatten()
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

fn fit_actions<const N: usize>(
    mut buttons: [Area; N],
    visible: Rect,
    canvas: Rect,
) -> Option<[Area; N]> {
    if visible.intersect(&canvas).is_empty() {
        return None;
    }
    let left = buttons.iter().map(|a| a.x).min()?;
    let right = buttons.iter().map(|a| a.x + a.w).max()?;
    let top = buttons.iter().map(|a| a.y).min()?;
    let bottom = buttons.iter().map(|a| a.y + a.h).max()?;
    let dx = (canvas.x as i32 + 2 - left).max(0) + (canvas.right() as i32 - 2 - right).min(0);
    let dy = (canvas.y as i32 + 2 - top).max(0) + (canvas.bottom() as i32 - 2 - bottom).min(0);
    for a in &mut buttons {
        a.x += dx;
        a.y += dy;
    }
    Some(buttons)
}
