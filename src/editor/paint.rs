use super::*;

pub(super) fn centered_text(rect: Rect, text: &Layout) -> Point {
    rect.center() - Point::new(text.width() * 0.5, text.height() * 0.5)
}

pub(super) fn meter_release(previous: f32, reading: f32, seconds: f32) -> f32 {
    reading.max(previous * 10.0f32.powf(-40.0 * seconds / 20.0))
}

pub(super) fn level_label(level: f64) -> String {
    let rounded = format!("{level:.0}");
    format!("{} dB", if rounded == "-0" { "0" } else { &rounded })
}

impl Editor {
    pub(super) fn module_badge(&mut self, patch: &Patch, module: &Module) -> Option<String> {
        if patch
            .modules
            .iter()
            .filter(|m| m.spec.kind == module.spec.kind)
            .count()
            < 2
        {
            return None;
        }
        let title = self
            .fonts
            .layout(module.spec.title, &TextStyle::new(self.bold.clone(), 12.0));
        Some(self.ellipsis(
            &module.id,
            (layout::WIDTH - 30.0 - title.width()).max(0.0),
            10.0,
            false,
        ))
    }

    fn text(&mut self, s: &mut Scene, text: &str, at: Point, size: f32, bold: bool, color: u32) {
        let style = TextStyle::new(
            if bold {
                self.bold.clone()
            } else {
                self.regular.clone()
            },
            size,
        );
        s.text(&self.fonts.layout(text, &style), at, Color::hex(color));
    }

    fn right_text(
        &mut self,
        s: &mut Scene,
        text: &str,
        at: Point,
        size: f32,
        bold: bool,
        color: u32,
    ) {
        let style = TextStyle::new(
            if bold {
                self.bold.clone()
            } else {
                self.regular.clone()
            },
            size,
        );
        let layout = self.fonts.layout(text, &style);
        s.text(
            &layout,
            Point::new(at.x - layout.width(), at.y),
            Color::hex(color),
        );
    }

    fn ellipsis(&mut self, text: &str, width: f32, size: f32, bold: bool) -> String {
        let style = TextStyle::new(
            if bold {
                self.bold.clone()
            } else {
                self.regular.clone()
            },
            size,
        );
        if self.fonts.layout(text, &style).width() <= width {
            return text.into();
        }
        let mut t = text.to_string();
        while !t.is_empty() {
            t.pop();
            if self.fonts.layout(&format!("{t}…"), &style).width() <= width {
                return format!("{t}…");
            }
        }
        String::new()
    }

    fn hit(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, action });
    }

    fn button(&mut self, s: &mut Scene, rect: Rect, title: &str, action: Action, enabled: bool) {
        if enabled && rect.contains(self.pointer) {
            s.fill_rect(rect, Color::hex(0x24262a));
        }
        self.text(
            s,
            title,
            Point::new(rect.x + 5.0, rect.y + 5.0),
            10.0,
            false,
            if enabled { VALUE } else { 0x44474a },
        );
        if enabled {
            self.hit(rect, action);
        }
    }

    pub(super) fn paint_top(&mut self, s: &mut Scene, ui: &Ui, snap: &Snapshot) {
        let w = ui.width() as f32;
        s.fill_rect(Rect::new(0.0, 0.0, w, 56.0), Color::hex(0x141719));
        line(s, Point::new(0.0, 55.5), Point::new(w, 55.5), BORDER);
        let mut x = w - 658.0;
        let filename = snap
            .file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{}.patch", snap.patch.name));
        let filename = self.ellipsis(
            &filename,
            (x - 32.0 - if snap.dirty { 10.0 } else { 0.0 }).max(70.0),
            15.0,
            true,
        );
        let filename = format!("{filename}{}", if snap.dirty { "*" } else { "" });
        let title_width = self
            .fonts
            .layout(&filename, &TextStyle::new(self.bold.clone(), 15.0))
            .width();
        let disk = snap.disk_changed
            && self.kept_disk != Some(snap.notice.as_ref().map_or(0, |n| n.serial));
        let notice = self.notice.clone().or_else(|| {
            snap.notice
                .as_ref()
                .filter(|_| !snap.disk_changed || disk)
                .cloned()
        });
        let notice_x = 18.0 + title_width + 18.0;
        let stacked = notice.is_some() && x - notice_x < 100.0;
        self.text(
            s,
            &filename,
            Point::new(18.0, if stacked { 8.0 } else { 18.0 }),
            15.0,
            true,
            TITLE,
        );
        if let Some(notice) = notice {
            let text = notice.localized(ui.language());
            let error = notice.error;
            let (nx, ny, space) = if stacked {
                (18.0, 34.0, x - 32.0)
            } else {
                (notice_x, 22.0, x - notice_x - 16.0)
            };
            let t = self.ellipsis(text, space.max(0.0), 10.0, false);
            self.text(
                s,
                &t,
                Point::new(nx, ny),
                10.0,
                false,
                if error { RED } else { LABEL },
            );
        }
        for (title, width, action, on) in [
            ("NEW", 34.0, Action::New, true),
            ("OPEN", 40.0, Action::Open, self.request.is_none()),
            ("SAVE", 40.0, Action::Save(false), self.request.is_none()),
            ("UNDO", 40.0, Action::Undo, snap.can_undo),
            ("REDO", 40.0, Action::Redo, snap.can_redo),
        ] {
            self.button(s, Rect::new(x, 17.0, width, 23.0), title, action, on);
            x += width + 2.0;
        }
        self.button(s, Rect::new(x, 17.0, 36.0, 23.0), "RUN", Action::Run, true);
        s.fill_rect(
            Rect::new(x + 5.0, 42.0, 23.0, 2.0),
            Color::hex(if self.run { 0x49a471 } else { BORDER }),
        );
        x += 44.0;
        self.text(s, "LEVEL", Point::new(x, 22.0), 10.0, false, LABEL);
        x += 39.0;
        let track = Rect::new(x, 17.0, 80.0, 24.0);
        slider(
            s,
            Rect::new(x, 27.0, 80.0, 4.0),
            ui.normalized("level") as f32,
            VALUE,
        );
        self.hit(track, Action::Host("level", track));
        self.right_text(
            s,
            &level_label(ui.value("level")),
            Point::new(x + 126.0, 22.0),
            10.0,
            false,
            LABEL,
        );
        if disk {
            self.button(
                s,
                Rect::new(w - 304.0, 1.0, 51.0, 18.0),
                "RELOAD",
                Action::Reload,
                true,
            );
            self.button(
                s,
                Rect::new(w - 250.0, 1.0, 37.0, 18.0),
                "KEEP",
                Action::Keep,
                true,
            );
        }
        let dt = self.meter_time.elapsed().as_secs_f32();
        self.meter_time = Instant::now();
        let readings = self.shared.as_ref().map_or([0.0; 2], |v| v.meters.take());
        for (i, &reading) in readings.iter().enumerate() {
            self.peaks[i] = reading.max(self.peaks[i] * (-dt * 0.8).exp());
            self.bars[i] = meter_release(self.bars[i], reading, dt);
            let y = 17.0 + i as f32 * 16.0;
            self.text(
                s,
                if i == 0 { "L" } else { "R" },
                Point::new(w - 181.0, y - 2.0),
                9.0,
                false,
                LABEL,
            );
            let r = Rect::new(w - 168.0, y, 150.0, 6.0);
            s.fill_rect(r, Color::hex(BG));
            let norm = |v: f32| ((20.0 * v.max(0.000001).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
            s.fill_rect(
                Rect::new(r.x, r.y, r.w * norm(self.bars[i]), r.h),
                Color::hex(0x49a471),
            );
            let peak = norm(self.peaks[i]);
            if peak > 0.0 {
                s.fill_rect(
                    Rect::new(r.x + (r.w * peak).min(r.w - 1.0), r.y, 1.0, 6.0),
                    Color::hex(TITLE),
                );
            }
        }
    }

    pub(super) fn paint_canvas(&mut self, s: &mut Scene, ui: &Ui, p: &Patch) {
        let c = Self::canvas(ui);
        s.push_clip_rect(c);
        let mut spacing = 34.0;
        while spacing * self.zoom < 14.0 {
            spacing *= 2.0;
        }
        let lo = self.world(Point::new(c.x, c.y));
        let hi = self.world(Point::new(c.right(), c.bottom()));
        let x0 = (lo.x / spacing).floor() as i32;
        let x1 = (hi.x / spacing).ceil() as i32;
        let y0 = (lo.y / spacing).floor() as i32;
        let y1 = (hi.y / spacing).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let pos = self.screen(Point::new(x as f32 * spacing, y as f32 * spacing));
                s.fill_rect(
                    Rect::new(pos.x.floor(), pos.y.floor(), 1.0, 1.0),
                    Color::hex(if (x + y) % 2 == 0 { 0x262a2e } else { 0x1b1f22 }),
                );
            }
        }
        s.push_transform(
            Affine::scale(self.zoom, self.zoom).then(&Affine::translate(self.pan.x, self.pan.y)),
        );
        for (i, cable) in p.cables.iter().enumerate() {
            if matches!(&self.drag,Some(Drag::Cable {removed:Some(c),..}) if c==cable) {
                continue;
            }
            let Some((a, b)) = endpoints(p, cable) else {
                continue;
            };
            let curve = curve(a, b);
            let bounds = Rect::from_ltrb(
                curve.iter().map(|p| p.x).fold(f32::INFINITY, f32::min),
                a.y.min(b.y),
                curve.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max),
                a.y.max(b.y),
            )
            .inflate(5.0);
            let visible = Rect::from_ltrb(lo.x, lo.y, hi.x, hi.y);
            if bounds.intersect(&visible).is_empty() {
                continue;
            }
            let selected = self.cable.as_ref() == Some(cable);
            let mut stroke = Stroke::width(if selected { 2.0 } else { 1.5 });
            let feedback = self.feedback.get(i).copied().unwrap_or(false);
            if feedback {
                stroke = stroke.with_dash(Dash::new(5.0, 4.0));
            }
            cable_path(
                s,
                curve,
                &stroke,
                if selected {
                    RED
                } else if feedback {
                    0xc08a3e
                } else {
                    0x8b8d90
                },
            );
        }
        let active = match &self.drag {
            Some(Drag::Cable { fixed, .. }) => Some(fixed.clone()),
            _ => None,
        };
        let target = active.as_ref().and_then(|fixed| self.target(p, fixed));
        for m in &p.modules {
            let rect = node_rect(m);
            if rect
                .inflate(8.0 / self.zoom)
                .intersect(&Rect::from_ltrb(lo.x, lo.y, hi.x, hi.y))
                .is_empty()
            {
                continue;
            }
            s.fill_rect(rect, Color::hex(0x151618));
            s.stroke_rect(
                rect,
                &Stroke::width(1.0),
                Color::hex(if self.selected.contains(&m.id) {
                    RED
                } else {
                    0x26282c
                }),
            );
            self.text(
                s,
                m.spec.title,
                Point::new(rect.x + 10.0, rect.y + layout::title_y() - 10.0),
                12.0,
                true,
                TITLE,
            );
            if let Some(id) = self.module_badge(p, m) {
                self.right_text(
                    s,
                    &id,
                    Point::new(rect.right() - 10.0, rect.y + layout::title_y() - 9.0),
                    10.0,
                    false,
                    LABEL,
                );
            }
            for (i, param) in m.spec.params.iter().enumerate() {
                let y = rect.y + layout::param_y(i) - 9.0;
                self.text(
                    s,
                    param.name,
                    Point::new(rect.x + 10.0, y),
                    10.0,
                    false,
                    LABEL,
                );
                self.right_text(
                    s,
                    &param.display(m.values[i]),
                    Point::new(rect.right() - 10.0, y),
                    10.0,
                    true,
                    VALUE,
                );
            }
            for output in [false, true] {
                let ports = if output {
                    m.spec.outputs
                } else {
                    m.spec.inputs
                };
                for (i, port) in ports.iter().enumerate() {
                    let at = if output {
                        layout::output_at(m, i)
                    } else {
                        layout::input_at(m, i)
                    };
                    let compatible = active.as_ref().is_none_or(|fixed| fixed.output != output);
                    let matches = |socket: &Socket| {
                        socket.port.module == m.id
                            && socket.port.port == i
                            && socket.output == output
                    };
                    let bright = target.as_ref().is_some_and(matches)
                        || active.as_ref().is_some_and(matches);
                    let col =
                        if bright {
                            Color::WHITE
                        } else if active.is_some() && compatible {
                            Color::hex(TITLE)
                        } else {
                            Color::hex(if output { RED } else { 0xa0a2a5 })
                                .with_alpha(if compatible { 1.0 } else { 0.25 })
                        };
                    s.fill_circle(
                        Point::new(at[0], at[1]),
                        if bright { 4.0 } else { 3.5 },
                        col,
                    );
                    if output {
                        self.right_text(
                            s,
                            port.key,
                            Point::new(rect.right() - 10.0, at[1] - 6.0),
                            10.0,
                            false,
                            LABEL,
                        );
                    } else {
                        self.text(
                            s,
                            port.key,
                            Point::new(rect.x + 10.0, at[1] - 6.0),
                            10.0,
                            false,
                            LABEL,
                        );
                    }
                }
            }
        }
        if let Some(fixed) = active
            && let Some(at) = Self::socket_at(p, &fixed)
        {
            let end = target
                .as_ref()
                .and_then(|t| Self::socket_at(p, t))
                .unwrap_or_else(|| self.world(self.pointer));
            cable_path(
                s,
                if fixed.output {
                    curve(at, end)
                } else {
                    curve(end, at)
                },
                &Stroke::width(1.5),
                0xffffff,
            );
        }
        if let Some(Drag::Add { kind, .. }) = &self.drag {
            let spec = crate::catalogue::spec(kind).unwrap();
            let [w, h] = layout::size(spec);
            let at = self.world(self.pointer);
            s.stroke_rect(
                Rect::new(at.x - w / 2.0, at.y - h / 2.0, w, h),
                &Stroke::width(1.0),
                Color::hex(TITLE).with_alpha(0.4),
            );
        }
        s.pop_transform();
        if let Some(Drag::Marquee { start, .. }) = &self.drag {
            let r = between(*start, self.pointer);
            s.fill_rect(r, Color::hex(RED).with_alpha(0.06));
            s.stroke_rect(r, &Stroke::width(1.0), Color::hex(RED));
        }
        let badge = Rect::new(c.right() - 56.0, c.bottom() - 39.0, 38.0, 24.0);
        s.fill_rect(badge, Color::hex(0x1b1e21));
        let text = self.fonts.layout(
            &format!("{:.0}%", self.zoom * 100.0),
            &TextStyle::new(self.regular.clone(), 10.0),
        );
        s.text(&text, centered_text(badge, &text), Color::hex(LABEL));
        self.hit(badge, Action::Zoom);
        s.pop_clip();
    }

    pub(super) fn paint_left(&mut self, s: &mut Scene, ui: &Ui, p: &Patch) {
        let c = Self::canvas(ui);
        let h = ui.height() as f32;
        s.fill_rect(Rect::new(0.0, 56.0, c.x, h - 56.0), Color::hex(PANEL));
        line(
            s,
            Point::new(c.x - 0.5, 56.0),
            Point::new(c.x - 0.5, h),
            BORDER,
        );
        let viewport = Rect::new(0.0, 56.0, c.x - 1.0, h - 176.0);
        s.push_clip_rect(viewport);
        let mut y = 70.0 - self.left_scroll;
        for (group, title) in [
            (Group::Source, "SOURCE"),
            (Group::Control, "CONTROL"),
            (Group::Shape, "SHAPE"),
            (Group::Output, "OUTPUT"),
        ] {
            self.text(s, title, Point::new(16.0, y), 10.0, true, LABEL);
            y += 23.0;
            for spec in CATALOGUE.iter().filter(|v| v.group == group) {
                let r = Rect::new(8.0, y, c.x - 16.0, 22.0);
                if r.contains(self.pointer) && viewport.contains(self.pointer) {
                    s.fill_rect(r, Color::hex(0x24262a));
                }
                self.text(s, spec.title, Point::new(17.0, y + 5.0), 10.0, false, VALUE);
                let hit = r.intersect(&viewport);
                if !hit.is_empty() {
                    self.hit(hit, Action::Add(spec.kind));
                }
                y += 22.0;
            }
            y += 16.0;
        }
        self.left_height = y + self.left_scroll - 56.0;
        s.pop_clip();
        scroll_bar(s, viewport, self.left_scroll, self.left_height);
        let help = Rect::new(0.0, h - 120.0, c.x - 1.0, 120.0);
        s.fill_rect(help, Color::hex(BG));
        line(
            s,
            Point::new(0.0, h - 119.5),
            Point::new(c.x, h - 119.5),
            BORDER,
        );
        s.push_clip_rect(help);
        let hovered = self.hits.iter().find_map(|hit| {
            if hit.rect.contains(self.pointer) {
                if let Action::Add(kind) = hit.action {
                    crate::catalogue::spec(kind)
                } else {
                    None
                }
            } else {
                None
            }
        });
        let node = if c.contains(self.pointer) {
            self.node_hit(p, self.pointer)
        } else {
            None
        };
        let socket = if c.contains(self.pointer) {
            self.port_hit(p, self.pointer, 10.0, None)
        } else {
            None
        };
        let spec = hovered
            .or_else(|| {
                socket
                    .as_ref()
                    .and_then(|v| p.module(&v.port.module).map(|m| m.spec))
            })
            .or_else(|| node.map(|m| m.spec))
            .or_else(|| {
                self.last_selected
                    .as_ref()
                    .and_then(|id| p.module(id).map(|m| m.spec))
            });
        if let Some(spec) = spec {
            self.text(
                s,
                spec.title,
                Point::new(14.0, h - 106.0),
                12.0,
                true,
                TITLE,
            );
            let ja = ui.language().starts_with("ja");
            let mut help = if ja {
                spec.help.ja.to_string()
            } else {
                spec.help.en.to_string()
            };
            if let Some(socket) = socket {
                let port = if socket.output {
                    spec.outputs.get(socket.port.port)
                } else {
                    spec.inputs.get(socket.port.port)
                };
                if let Some(port) = port {
                    help = format!(
                        "{}: {}\n{}",
                        port.key,
                        if ja { port.help.ja } else { port.help.en },
                        help
                    );
                }
            }
            let style = TextStyle::new(self.regular.clone(), 10.0)
                .with_max_width(c.x - 28.0)
                .with_line_height(1.35);
            s.text(
                &self.fonts.layout(&help, &style),
                Point::new(14.0, h - 85.0),
                Color::hex(LABEL),
            );
        }
        s.pop_clip();
    }

    pub(super) fn paint_right(&mut self, s: &mut Scene, ui: &Ui, snap: &Snapshot) {
        let c = Self::canvas(ui);
        let x = c.right();
        let w = ui.width() as f32 - x;
        let viewport = Rect::new(x, 56.0, w, ui.height() as f32 - 56.0);
        s.fill_rect(viewport, Color::hex(PANEL));
        line(
            s,
            Point::new(x + 0.5, 56.0),
            Point::new(x + 0.5, viewport.bottom()),
            BORDER,
        );
        s.push_clip_rect(viewport);
        let hit_start = self.hits.len();
        let left = x + 18.0;
        let right = ui.width() as f32 - 18.0;
        let mut y = 76.0 - self.right_scroll;
        if self.selected.len() == 1 {
            if let Some(m) = snap.patch.module(&self.selected[0]).cloned() {
                self.text(s, m.spec.title, Point::new(left, y), 12.0, true, TITLE);
                y += 26.0;
                self.text(s, "id", Point::new(left, y + 4.0), 10.0, false, LABEL);
                let r = Rect::new(left + 28.0, y - 1.0, w - 64.0, 23.0);
                self.text(s, &m.id, Point::new(r.x + 3.0, y + 4.0), 10.0, true, VALUE);
                self.hit(r, Action::Rename(m.id.clone()));
                y += 37.0;
                for (i, param) in m.spec.params.iter().enumerate() {
                    self.text(s, param.name, Point::new(left, y), 10.0, false, LABEL);
                    match param.kind {
                        ParamKind::Number { .. } => {
                            self.right_text(
                                s,
                                &param.display(m.values[i]),
                                Point::new(right, y),
                                10.0,
                                true,
                                VALUE,
                            );
                            let row = Rect::new(left, y - 6.0, right - left, 34.0);
                            slider(
                                s,
                                Rect::new(left, y + 20.0, right - left, 4.0),
                                param.to_unit(m.values[i]),
                                VALUE,
                            );
                            self.hit(row, Action::Slider(m.id.clone(), i, row));
                            self.hit(
                                Rect::new(right - 85.0, y - 5.0, 85.0, 19.0),
                                Action::Value(m.id.clone(), i),
                            );
                            y += 46.0;
                        }
                        ParamKind::Choice(choices) => {
                            y += 19.0;
                            let mut bx = left;
                            for (j, choice) in choices.iter().enumerate() {
                                let width = choice.len() as f32 * 6.1 + 12.0;
                                if bx + width > right && bx > left {
                                    bx = left;
                                    y += 25.0;
                                }
                                let r = Rect::new(bx, y, width, 21.0);
                                s.fill_rect(
                                    r,
                                    Color::hex(if m.values[i] as usize == j {
                                        0x33373c
                                    } else {
                                        0x202226
                                    }),
                                );
                                self.button(s, r, choice, Action::Choice(m.id.clone(), i, j), true);
                                bx += width + 4.0;
                            }
                            y += 37.0;
                        }
                    }
                }
                y += 10.0;
                self.text(s, "CONNECTIONS", Point::new(left, y), 10.0, true, LABEL);
                y += 23.0;
                for (output, ports) in [(false, m.spec.inputs), (true, m.spec.outputs)] {
                    for (i, port) in ports.iter().enumerate() {
                        let connections = snap.patch.cables.iter().filter(|c| {
                            if output {
                                c.from.module == m.id && c.from.port == i
                            } else {
                                c.to.module == m.id && c.to.port == i
                            }
                        });
                        if connections.clone().next().is_none() {
                            self.text(
                                s,
                                &format!("{}  {}  —", port.key, if output { "->" } else { "<-" }),
                                Point::new(left, y),
                                10.0,
                                false,
                                LABEL,
                            );
                            y += 24.0;
                        }
                        for cable in connections {
                            let other = if output { &cable.to } else { &cable.from };
                            let other_module = snap.patch.module(&other.module).unwrap();
                            let key = if output {
                                other_module.spec.inputs[other.port].key
                            } else {
                                other_module.spec.outputs[other.port].key
                            };
                            let label = self.ellipsis(
                                &format!(
                                    "{} {} {}.{}",
                                    port.key,
                                    if output { "->" } else { "<-" },
                                    other.module,
                                    key
                                ),
                                right - left - 22.0,
                                10.0,
                                false,
                            );
                            self.text(s, &label, Point::new(left, y), 10.0, false, LABEL);
                            self.button(
                                s,
                                Rect::new(right - 17.0, y - 5.0, 20.0, 22.0),
                                "x",
                                Action::Disconnect(cable.clone()),
                                true,
                            );
                            y += 24.0;
                        }
                    }
                }
                y += 15.0;
            }
        } else if self.selected.len() > 1 {
            self.text(
                s,
                &format!("{} MODULES SELECTED", self.selected.len()),
                Point::new(left, y),
                12.0,
                true,
                TITLE,
            );
            y += 43.0;
        } else {
            self.text(s, "PATCH", Point::new(left, y), 12.0, true, TITLE);
            y += 31.0;
            for label in [
                format!(
                    "{} {}",
                    snap.patch.modules.len(),
                    Self::message(ui, "modules", "モジュール")
                ),
                format!(
                    "{} {}",
                    snap.patch.cables.len(),
                    Self::message(ui, "cables", "ケーブル")
                ),
            ] {
                self.text(s, &label, Point::new(left, y), 10.0, false, VALUE);
                y += 23.0;
            }
            let path = snap
                .file
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| Self::message(ui, "Unsaved patch", "未保存のパッチ").into());
            let path = self.ellipsis(&path, right - left, 10.0, false);
            self.text(s, &path, Point::new(left, y + 5.0), 10.0, false, LABEL);
            y += 40.0;
            let load = self.shared.as_ref().map_or(0.0, |s| s.meters.load());
            self.text(
                s,
                &format!(
                    "{}  {:.1}%",
                    Self::message(ui, "DSP load", "DSP 負荷"),
                    load * 100.0
                ),
                Point::new(left, y),
                10.0,
                false,
                LABEL,
            );
            y += 38.0;
            self.text(s, "MACROS", Point::new(left, y), 10.0, true, LABEL);
            y += 25.0;
            for (i, key) in [
                "macro1", "macro2", "macro3", "macro4", "macro5", "macro6", "macro7", "macro8",
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    s,
                    &format!("Macro {}", i + 1),
                    Point::new(left, y),
                    10.0,
                    false,
                    LABEL,
                );
                self.right_text(
                    s,
                    &format!("{:.2}", ui.value(key)),
                    Point::new(right, y),
                    10.0,
                    true,
                    VALUE,
                );
                let track = Rect::new(left, y - 5.0, right - left, 32.0);
                slider(
                    s,
                    Rect::new(left, y + 18.0, right - left, 4.0),
                    ui.normalized(key) as f32,
                    VALUE,
                );
                self.hit(track, Action::Host(key, track));
                y += 40.0;
            }
            y += 15.0;
            for label in self.controls(ui) {
                self.text(s, label, Point::new(left, y), 10.0, false, LABEL);
                y += 19.0;
            }
        }
        if !self.selected.is_empty() {
            self.button(
                s,
                Rect::new(left, y, 87.0, 25.0),
                "DUPLICATE",
                Action::Duplicate,
                true,
            );
            self.button(
                s,
                Rect::new(left + 95.0, y, 65.0, 25.0),
                "DELETE",
                Action::Delete,
                true,
            );
            y += 40.0;
        }
        for hit in &mut self.hits[hit_start..] {
            hit.rect = hit.rect.intersect(&viewport);
        }
        self.right_height = y + self.right_scroll - 56.0 + 16.0;
        s.pop_clip();
        scroll_bar(s, viewport, self.right_scroll, self.right_height);
    }

    pub(super) fn paint_typing(&mut self, s: &mut Scene, ui: &Ui) {
        let Some(t) = &self.typing else {
            return;
        };
        let c = Self::canvas(ui);
        let viewport = if t.inspector {
            Rect::new(c.right(), 56.0, ui.width() as f32 - c.right(), c.h)
        } else {
            c
        };
        let r = if t.inspector {
            self.hits
                .iter()
                .find(|h| match &h.action {
                    Action::Value(id, i) => id == &t.id && t.param == Some(*i),
                    Action::Rename(id) => id == &t.id && t.param.is_none(),
                    _ => false,
                })
                .map_or(t.rect, |h| h.rect)
        } else {
            let Some(m) = self.snapshot.as_ref().and_then(|s| s.patch.module(&t.id)) else {
                self.typing = None;
                ui.set_text_input(None);
                return;
            };
            let pos = self.screen(Point::new(
                m.at[0] + layout::WIDTH - 94.0,
                m.at[1] + layout::param_y(t.param.unwrap()) - 12.0,
            ));
            Rect::new(pos.x, pos.y, (94.0 * self.zoom).max(80.0), 24.0)
        };
        let text = t.text.clone();
        let caret = t.caret;
        let all = t.select_all;
        self.typing.as_mut().unwrap().rect = r;
        ui.set_text_input(Some((r.x as f64 + 4.0, r.bottom() as f64)));
        s.push_clip_rect(viewport);
        s.fill_rect(r, Color::hex(BG));
        s.stroke_rect(r, &Stroke::width(1.0), Color::hex(RED));
        s.push_clip_rect(r);
        let style = TextStyle::new(self.regular.clone(), 11.0);
        let prefix = self.fonts.layout(&text[..caret], &style).width();
        let offset = (prefix - r.w + 12.0).max(0.0);
        if all {
            s.fill_rect(
                Rect::new(
                    r.x + 4.0,
                    r.y + 3.0,
                    (self.fonts.layout(&text, &style).width()).min(r.w - 8.0),
                    r.h - 6.0,
                ),
                Color::hex(0x483036),
            );
        }
        self.text(
            s,
            &text,
            Point::new(r.x + 4.0 - offset, r.y + 4.0),
            11.0,
            false,
            TITLE,
        );
        s.fill_rect(
            Rect::new(r.x + 4.0 + prefix - offset, r.y + 3.0, 1.0, r.h - 6.0),
            Color::hex(TITLE),
        );
        s.pop_clip();
        s.pop_clip();
    }
}

fn line(s: &mut Scene, a: Point, b: Point, color: u32) {
    s.stroke_line(a, b, &Stroke::width(1.0), Color::hex(color));
}

fn slider(s: &mut Scene, r: Rect, t: f32, color: u32) {
    s.fill_rect(r, Color::hex(BG));
    s.fill_rect(
        Rect::new(r.x, r.y, r.w * t.clamp(0.0, 1.0), r.h),
        Color::hex(color),
    );
}

fn cable_path(s: &mut Scene, c: [Point; 4], stroke: &Stroke, color: u32) {
    let mut path = Path::new();
    path.move_to(c[0]).cubic_to(c[1], c[2], c[3]);
    s.stroke_path(&path, stroke, Color::hex(color));
}

pub(super) fn endpoints(p: &Patch, c: &Cable) -> Option<(Point, Point)> {
    Some((
        Editor::socket_at(
            p,
            &Socket {
                port: c.from.clone(),
                output: true,
            },
        )?,
        Editor::socket_at(
            p,
            &Socket {
                port: c.to.clone(),
                output: false,
            },
        )?,
    ))
}

pub(super) fn between(a: Point, b: Point) -> Rect {
    Rect::from_ltrb(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
}

fn scroll_bar(s: &mut Scene, r: Rect, offset: f32, total: f32) {
    if total > r.h {
        s.fill_rect(
            Rect::new(
                r.right() - 4.0,
                r.y + offset / total * r.h,
                2.0,
                (r.h * r.h / total).max(16.0),
            ),
            Color::hex(0x41454a),
        );
    }
}
