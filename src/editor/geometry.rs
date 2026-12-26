use super::*;

impl Editor {
    pub(super) fn place(&self, m: &Module) -> Place {
        Place::module(m, (self.pan.x as f64, self.pan.y as f64), self.zoom as f64)
    }

    pub(super) fn port_radius(&self) -> f32 {
        if self.zoom < 0.5 { 4.0 } else { 6.0 }
    }

    pub(super) fn ordered<'a>(&self, p: &'a Patch) -> Vec<&'a Module> {
        let mut modules: Vec<_> = p.modules.iter().collect();
        modules.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
        modules
    }

    pub(super) fn socket(&self, patch: &Patch, socket: &Socket) -> Option<Point> {
        let m = patch.module(&socket.port.module)?;
        let (x, y) = self.place(m).port(m.spec, socket.output, socket.port.port);
        Some(Point::new(x as f32, y as f32))
    }

    pub(super) fn port_hit(
        &self,
        patch: &Patch,
        point: Point,
        radius: f32,
        direction: Option<bool>,
    ) -> Option<Socket> {
        let mut best = radius;
        let mut found = None;
        for m in self.ordered(patch).into_iter().rev() {
            let b = self.place(m);
            for output in [false, true] {
                if direction.is_some_and(|d| d != output) {
                    continue;
                }
                let ports = if output {
                    m.spec.outputs
                } else {
                    m.spec.inputs
                };
                for i in 0..ports.len() {
                    let (x, y) = self.place(m).port(m.spec, output, i);
                    let d = (Point::new(x as f32, y as f32) - point).length();
                    if d <= best {
                        best = d;
                        found = Some(Socket {
                            port: Port {
                                module: m.id.clone(),
                                port: i,
                            },
                            output,
                        });
                    }
                }
            }
            if found.is_some() {
                return found;
            }
            // A front or stage hides sockets belonging to solids behind it.
            if rect(b.base()).contains(point) {
                break;
            }
        }
        found
    }

    pub(super) fn body_hit<'a>(
        &self,
        patch: &'a Patch,
        point: Point,
        rise: bool,
    ) -> Option<&'a Module> {
        self.ordered(patch).into_iter().rev().find(|m| {
            let b = self.place(m);
            let r = if rise {
                Rect::new(
                    b.x as f32 + b.w as f32 * 0.2,
                    b.y as f32,
                    b.w as f32 * 0.6,
                    (b.top - b.y) as f32,
                )
            } else {
                rect(b.base())
            };
            r.contains(point)
        })
    }

    pub(super) fn node_hit<'a>(&self, patch: &'a Patch, point: Point) -> Option<&'a Module> {
        self.body_hit(patch, point, false)
            .or_else(|| self.body_hit(patch, point, true))
    }

    pub(super) fn param_hit(&self, m: &Module, point: Point) -> Option<usize> {
        if !self.place(m).params() {
            return None;
        }
        let b = self.place(m);
        (0..crate::look::signs::cell_count(m.spec)).find(|&i| {
            let mut a = b.cell(m.spec, i);
            if m.spec.kind == "sequencer" && i > 0 {
                a.w += 1;
            }
            a.contains(point.x as f64, point.y as f64)
        })
    }

    pub(super) fn endpoints(&self, p: &Patch, c: &Cable) -> Option<(Point, Point)> {
        Some((
            self.socket(
                p,
                &Socket {
                    port: c.from.clone(),
                    output: true,
                },
            )?,
            self.socket(
                p,
                &Socket {
                    port: c.to.clone(),
                    output: false,
                },
            )?,
        ))
    }

    pub(super) fn cable_hit(&self, p: &Patch, point: Point) -> Option<Cable> {
        p.cables
            .iter()
            .rev()
            .find(|c| {
                if !self.cable_visible(c) {
                    return false;
                }
                let Some((a, b)) = self.endpoints(p, c) else {
                    return false;
                };
                crate::look::paint::route(
                    (a.x as i32, a.y as i32),
                    (b.x as i32, b.y as i32),
                    self.zoom as f64,
                )
                .dots
                .iter()
                .any(|&(x, y)| (point - Point::new(x as f32, y as f32)).length() <= 3.0)
            })
            .cloned()
    }

    pub(super) fn cable_visible(&self, c: &Cable) -> bool {
        !matches!(&self.drag,Some(Drag::Cable {removed:Some(removed),..}) if removed==c)
    }
}
