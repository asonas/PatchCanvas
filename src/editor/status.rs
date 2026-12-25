use super::*;
use crate::look::{paint::HeaderKey, signs};

impl Editor {
    pub(super) fn load_theme(ui: &Ui) -> bool {
        if cfg!(test) && std::env::var_os("PATCH_THEME_CHILD").is_none() {
            return ui.system_dark();
        }
        ferritron::settings::<crate::PatchCanvas>()
            .get("light")
            .and_then(|v| v.as_str().map(|s| s == "night"))
            .unwrap_or_else(|| ui.system_dark())
    }
    pub(super) fn save_theme(&self) {
        if !cfg!(test) || std::env::var_os("PATCH_THEME_CHILD").is_some() {
            ferritron::settings::<crate::PatchCanvas>()
                .set("light", if self.night { "night" } else { "day" });
        }
    }
    pub(super) fn header_action(key: HeaderKey, a: Area) -> Action {
        match key {
            HeaderKey::New => Action::New,
            HeaderKey::Open => Action::Open,
            HeaderKey::Save => Action::Save(false),
            HeaderKey::Reload => Action::Reload,
            HeaderKey::Keep => Action::Keep,
            HeaderKey::Undo => Action::Undo,
            HeaderKey::Redo => Action::Redo,
            HeaderKey::Fit => Action::Zoom,
            HeaderKey::Arrange => Action::Arrange,
            HeaderKey::Play => Action::Run,
            HeaderKey::Volume => Action::Host("level", rect(a)),
            HeaderKey::Theme => Action::Theme,
            HeaderKey::Help => Action::Help,
        }
    }
    pub(super) fn header_name(&self, key: HeaderKey, ui: &Ui) -> &'static str {
        let (en, ja) = match key {
            HeaderKey::New => ("New", "新規"),
            HeaderKey::Open => ("Open", "開く"),
            HeaderKey::Save => ("Save", "保存"),
            HeaderKey::Reload => ("Reload", "読み直す"),
            HeaderKey::Keep => ("Keep", "このまま"),
            HeaderKey::Undo => ("Undo", "取り消し"),
            HeaderKey::Redo => ("Redo", "やり直し"),
            HeaderKey::Fit => ("Fit", "全体"),
            HeaderKey::Arrange => ("Arrange", "整列"),
            HeaderKey::Play => ("Play", "鳴らす"),
            HeaderKey::Volume => ("Volume", "音量"),
            HeaderKey::Theme => ("Day / night", "昼夜"),
            HeaderKey::Help => ("Controls", "操作一覧"),
        };
        let text = Text { en, ja };
        Self::message(ui, text.en, text.ja)
    }

    pub(super) fn status(&self, patch: &Patch, ui: &Ui) -> (String, String, String) {
        if let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(self.pointer))
        {
            match &hit.action {
                Action::Add(k) => return ("hand".into(), (*k).into(), String::new()),
                Action::Host(k, _) if *k != "level" => {
                    return ("amount".into(), (*k).into(), format!("{:.2}", ui.value(k)));
                }
                _ => {}
            }
        }
        if Self::canvas(ui).contains(self.pointer) {
            if let Some(s) = self.port_hit(patch, self.pointer, self.port_radius(), None) {
                let m = patch.module(&s.port.module).unwrap();
                let port = if s.output {
                    &m.spec.outputs[s.port.port]
                } else {
                    &m.spec.inputs[s.port.port]
                };
                let name = format!("{}.{}", m.id, port.key);
                let cable = patch.cables.iter().find(|c| {
                    if s.output {
                        c.from == s.port
                    } else {
                        c.to == s.port
                    }
                });
                let name = cable.map_or(name, |c| cable_name(patch, c));
                let icon = match port.signal {
                    Signal::Audio => "port_audio",
                    Signal::Control => "port_control",
                    Signal::Gate => "port_gate",
                };
                return (icon.into(), name, String::new());
            }
            if let Some(m) = self.body_hit(patch, self.pointer, false) {
                if let Some(i) = self.param_hit(m, self.pointer) {
                    let cells = signs::cells(m.spec, &m.values);
                    return (
                        cells[i].icon.into(),
                        format!("{}.{}", m.id, m.spec.params[i].key),
                        cells[i].text.clone(),
                    );
                }
                return ("hand".into(), m.id.clone(), m.spec.kind.into());
            }
            if let Some(c) = self.cable_hit(patch, self.pointer) {
                return ("cable".into(), cable_name(patch, &c), String::new());
            }
            if let Some(m) = self.body_hit(patch, self.pointer, true) {
                return ("hand".into(), m.id.clone(), m.spec.kind.into());
            }
        }
        let name = self
            .last_selected
            .as_ref()
            .filter(|id| patch.module(id).is_some())
            .cloned()
            .unwrap_or_default();
        (
            if name.is_empty() {
                String::new()
            } else {
                "pencil".into()
            },
            name,
            String::new(),
        )
    }
}

pub(super) fn cable_name(p: &Patch, c: &Cable) -> String {
    let from = p.module(&c.from.module).unwrap();
    let to = p.module(&c.to.module).unwrap();
    format!(
        "{}.{} > {}.{}",
        from.id, from.spec.outputs[c.from.port].key, to.id, to.spec.inputs[c.to.port].key
    )
}

pub(super) fn wrap(text: &str, width: i32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for c in text.chars() {
        if c == '\n' || crate::look::art::width(&format!("{}{c}", lines.last().unwrap())) > width {
            if lines.len() == 3 {
                break;
            }
            lines.push(String::new());
        }
        if c != '\n' {
            lines.last_mut().unwrap().push(c);
        }
    }
    lines
}
