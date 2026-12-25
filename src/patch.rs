use crate::catalogue::{self, CATALOGUE, ModuleSpec, ParamKind};
use std::fmt;

pub(crate) struct StateText {
    pub patch: String,
    pub baseline: String,
    pub dirty: bool,
    pub file: Option<String>,
}
impl StateText {
    pub fn encode(&self) -> String {
        let mut t = toml::Table::new();
        t.insert("patch".into(), self.patch.clone().into());
        t.insert("baseline".into(), self.baseline.clone().into());
        t.insert("dirty".into(), self.dirty.into());
        if let Some(file) = &self.file {
            t.insert("file".into(), file.clone().into());
        }
        toml::to_string(&t).expect("state contains strings and a bool")
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let t = text.parse::<toml::Table>().map_err(|e| e.to_string())?;
        let patch = t
            .get("patch")
            .and_then(toml::Value::as_str)
            .ok_or("state requires patch text")?
            .to_string();
        let dirty = t
            .get("dirty")
            .and_then(toml::Value::as_bool)
            .ok_or("state requires dirty bool")?;
        let baseline = if dirty {
            t.get("baseline")
                .and_then(toml::Value::as_str)
                .ok_or("dirty state requires baseline")?
                .to_string()
        } else {
            patch.clone()
        };
        let file = t
            .get("file")
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or("state file must be a string")
            })
            .transpose()?;
        Ok(Self {
            patch,
            baseline,
            dirty,
            file,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub id: String,
    pub spec: &'static ModuleSpec,
    pub values: Vec<f32>,
    pub at: [f32; 2],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub module: String,
    pub port: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Cable {
    pub from: Port,
    pub to: Port,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub name: String,
    pub modules: Vec<Module>,
    pub cables: Vec<Cable>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PatchError {
    pub line: Option<usize>,
    pub text: String,
}
impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(n) = self.line {
            write!(f, "line {n}: ")?;
        }
        write!(f, "{}", self.text)
    }
}
impl std::error::Error for PatchError {}
#[derive(Clone, Debug, PartialEq)]
pub struct ConnectError(pub String);
impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ConnectError {}
fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}
impl Patch {
    pub fn parse(text: &str) -> Result<Self, PatchError> {
        let table = text.parse::<toml::Table>().map_err(|e| PatchError {
            line: e
                .span()
                .map(|s| text[..s.start].bytes().filter(|&b| b == b'\n').count() + 1),
            text: format!(
                "invalid TOML: {}; expected name, cables, and [modules.id] tables",
                e.message().replace(['\n', '\r'], " ")
            ),
        })?;
        let spans = toml::de::DeTable::parse(text).expect("already parsed");
        let line = |start: usize| Some(text[..start].bytes().filter(|&b| b == b'\n').count() + 1);
        let error = |key: &str, msg: String| PatchError {
            line: spans
                .get_ref()
                .iter()
                .find(|(k, _)| k.get_ref().as_ref() == key)
                .and_then(|(k, _)| line(k.span().start)),
            text: msg,
        };
        for key in table.keys() {
            if !["name", "cables", "modules"].contains(&key.as_str()) {
                return Err(error(
                    key,
                    format!("unknown field {key:?} (fields: name, cables, modules)"),
                ));
            }
        }
        let name = table
            .get("name")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| error("name", "name must be a string".into()))?;
        let mut p = Self {
            name: name.into(),
            modules: vec![],
            cables: vec![],
        };
        let mut missing = vec![];
        if let Some(value) = table.get("modules") {
            let modules = value
                .as_table()
                .ok_or_else(|| error("modules", "modules must be a table".into()))?;
            for (id, value) in modules {
                let module_spans = spans
                    .get_ref()
                    .get("modules")
                    .and_then(|v| v.get_ref().as_table())
                    .and_then(|t| t.get(id.as_str()));
                let local_error = |key: &str, msg: String| PatchError {
                    line: module_spans
                        .and_then(|v| v.get_ref().as_table())
                        .and_then(|t| t.get(key))
                        .and_then(|v| line(v.span().start)),
                    text: msg,
                };
                if !valid_id(id) {
                    return Err(PatchError {
                        line: spans
                            .get_ref()
                            .get("modules")
                            .and_then(|v| v.get_ref().as_table())
                            .and_then(|t| t.iter().find(|(k, _)| k.get_ref().as_ref() == id))
                            .and_then(|(k, _)| line(k.span().start)),
                        text: format!(
                            "invalid module id {id:?}: use lowercase ASCII letters, digits, _ or -; start with a lowercase letter"
                        ),
                    });
                }
                let t = value
                    .as_table()
                    .ok_or_else(|| error(id, format!("module {id:?}: expected a table")))?;
                let kind = t.get("type").and_then(toml::Value::as_str).unwrap_or("");
                let spec = catalogue::spec(kind).ok_or_else(|| {
                    local_error(
                        "type",
                        format!(
                            "module {id:?}: unknown type {kind:?} (types: {})",
                            CATALOGUE
                                .iter()
                                .map(|s| s.kind)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                })?;
                for key in t.keys() {
                    if key != "type" && key != "at" && !spec.params.iter().any(|s| s.key == key) {
                        return Err(local_error(
                            key,
                            format!(
                                "module {id:?}: unknown parameter {key:?} (parameters: type, at, {})",
                                spec.params
                                    .iter()
                                    .map(|s| s.key)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        ));
                    }
                }
                let mut values = vec![];
                for param in spec.params {
                    let v = if let Some(v) = t.get(param.key) {
                        let raw = match v {
                            toml::Value::String(s) => s.clone(),
                            _ => v.to_string(),
                        };
                        let parsed = match param.kind {
                            ParamKind::Choice(c) => {
                                c.iter().position(|choice| *choice == raw).map(|i| i as f32)
                            }
                            _ => param.parse(&raw),
                        };
                        parsed.ok_or_else(||local_error(param.key,format!("module {id:?}: parameter {:?}: invalid or out of range value {raw:?} (allowed: {})",param.key,match param.kind {ParamKind::Choice(c)=>c.join(", "),ParamKind::Number{min,max,unit,..}=>format!("{min}..{max} {unit}")})))?
                    } else {
                        param.clamp(param.default)
                    };
                    values.push(v);
                }
                let mut at = [0.0; 2];
                if let Some(v) = t.get("at") {
                    let a = v.as_array().filter(|a| a.len() == 2).ok_or_else(|| {
                        local_error(
                            "at",
                            format!("module {id:?}: at must be [x, y] with finite numbers"),
                        )
                    })?;
                    for i in 0..2 {
                        at[i] = a[i]
                            .as_float()
                            .or_else(|| a[i].as_integer().map(|v| v as f64))
                            .filter(|v| v.is_finite() && v.abs() <= f32::MAX as f64)
                            .ok_or_else(|| {
                                local_error(
                                    "at",
                                    format!("module {id:?}: at must contain finite numbers"),
                                )
                            })? as f32;
                    }
                } else {
                    missing.push(p.modules.len());
                }
                p.modules.push(Module {
                    id: id.clone(),
                    spec,
                    values,
                    at,
                });
            }
        }
        if let Some(value) = table.get("cables") {
            let cables = value.as_array().ok_or_else(|| {
                error(
                    "cables",
                    "cables must be an array of strings such as \"osc.out -> out.left\"".into(),
                )
            })?;
            for (index, v) in cables.iter().enumerate() {
                let error = |_: &str, msg: String| PatchError {
                    line: spans
                        .get_ref()
                        .get("cables")
                        .and_then(|v| v.get_ref().as_array())
                        .and_then(|a| a.get(index))
                        .and_then(|v| line(v.span().start)),
                    text: msg,
                };
                let s = v.as_str().ok_or_else(|| {
                    error(
                        "cables",
                        "cable must be a string: module.output -> module.input".into(),
                    )
                })?;
                let (a, b) = s.split_once("->").ok_or_else(|| {
                    error(
                        s,
                        "cable must have form module.output -> module.input".into(),
                    )
                })?;
                let endpoint = |s: &str, output: bool| -> Result<Port, PatchError> {
                    let (id, key) = s
                        .trim()
                        .split_once('.')
                        .ok_or_else(|| error(s.trim(), "port must have form module.port".into()))?;
                    let m = p.module(id).ok_or_else(|| {
                        error(
                            s.trim(),
                            format!(
                                "unknown module {id:?} (modules: {})",
                                p.modules
                                    .iter()
                                    .map(|m| m.id.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        )
                    })?;
                    let ports = if output {
                        m.spec.outputs
                    } else {
                        m.spec.inputs
                    };
                    let port = ports.iter().position(|p| p.key == key).ok_or_else(|| {
                        error(
                            s.trim(),
                            format!(
                                "module {id:?}: unknown {} port {key:?} (ports: {})",
                                if output { "output" } else { "input" },
                                ports.iter().map(|p| p.key).collect::<Vec<_>>().join(", ")
                            ),
                        )
                    })?;
                    Ok(Port {
                        module: id.into(),
                        port,
                    })
                };
                let from = endpoint(a, true)?;
                let to = endpoint(b, false)?;
                p.connect(from, to).map_err(|e| error(s, e.to_string()))?;
            }
        }
        if !missing.is_empty() {
            let mut auto = p.clone();
            crate::layout::arrange(&mut auto);
            let mut placed: Vec<usize> = (0..p.modules.len())
                .filter(|i| !missing.contains(i))
                .collect();
            for i in missing {
                p.modules[i].at = auto.modules[i].at;
                loop {
                    let a = &p.modules[i];
                    let sa = crate::layout::size(a.spec);
                    let collision = placed.iter().copied().find(|&j| {
                        let b = &p.modules[j];
                        let sb = crate::layout::size(b.spec);
                        a.at[0] < b.at[0] + sb[0]
                            && a.at[0] + sa[0] > b.at[0]
                            && a.at[1] < b.at[1] + sb[1] + 36.0
                            && a.at[1] + sa[1] + 36.0 > b.at[1]
                    });
                    if let Some(j) = collision {
                        p.modules[i].at[1] =
                            p.modules[j].at[1] + crate::layout::size(p.modules[j].spec)[1] + 36.0;
                    } else {
                        break;
                    }
                }
                placed.push(i);
            }
        }
        Ok(p)
    }
    pub fn to_text(&self) -> String {
        let quote = |s: &str| toml::Value::String(s.into()).to_string();
        let mut s = format!("name = {}\n\ncables = [\n", quote(&self.name));
        for c in &self.cables {
            let a = self.module(&c.from.module).unwrap();
            let b = self.module(&c.to.module).unwrap();
            s += &format!(
                "  {},\n",
                quote(&format!(
                    "{}.{} -> {}.{}",
                    a.id, a.spec.outputs[c.from.port].key, b.id, b.spec.inputs[c.to.port].key
                ))
            );
        }
        s += "]\n";
        for m in &self.modules {
            s += &format!(
                "\n[modules.{}]\ntype = {}\nat = [{}, {}]\n",
                m.id,
                quote(m.spec.kind),
                m.at[0],
                m.at[1]
            );
            for (param, &v) in m.spec.params.iter().zip(&m.values) {
                let val = match param.kind {
                    ParamKind::Choice(c) => quote(c[param.clamp(v) as usize]),
                    _ => catalogue::number(param.clamp(v)),
                };
                s += &format!("{} = {val}\n", param.key);
            }
        }
        s
    }
    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
    }
    pub fn module_mut(&mut self, id: &str) -> Option<&mut Module> {
        self.modules.iter_mut().find(|m| m.id == id)
    }
    pub fn add(&mut self, kind: &str, at: [f32; 2]) -> String {
        let spec = catalogue::spec(kind).expect("known module kind");
        let base = match kind {
            "oscillator" => "osc",
            "midi_input" => "midi",
            "adsr_envelope" => "env",
            "sequencer" => "seq",
            "output" => "out",
            _ => kind,
        };
        let mut id = base.to_string();
        let mut n = 2;
        while self.module(&id).is_some() {
            id = format!("{base}_{n}");
            n += 1;
        }
        self.modules.push(Module {
            id: id.clone(),
            spec,
            values: spec.params.iter().map(|p| p.clamp(p.default)).collect(),
            at,
        });
        id
    }
    pub fn remove(&mut self, ids: &[String]) {
        self.modules.retain(|m| !ids.contains(&m.id));
        self.cables
            .retain(|c| !ids.contains(&c.from.module) && !ids.contains(&c.to.module));
    }
    pub fn connect(&mut self, from: Port, to: Port) -> Result<(), ConnectError> {
        for (p, out) in [(&from, true), (&to, false)] {
            let m = self.module(&p.module).ok_or_else(|| {
                ConnectError(format!(
                    "unknown module {:?} (modules: {})",
                    p.module,
                    self.modules
                        .iter()
                        .map(|m| m.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?;
            let ports = if out { m.spec.outputs } else { m.spec.inputs };
            if p.port >= ports.len() {
                return Err(ConnectError(format!(
                    "module {:?}: invalid {} port {} (ports: {})",
                    m.id,
                    if out { "output" } else { "input" },
                    p.port,
                    ports
                        .iter()
                        .enumerate()
                        .map(|(i, p)| format!("{i}: {}", p.key))
                        .collect::<Vec<_>>()
                        .join(", ")
                )));
            }
        }
        let c = Cable { from, to };
        if self.cables.contains(&c) {
            return Err(ConnectError(
                "duplicate cable; connect each output/input pair only once".into(),
            ));
        }
        self.cables.push(c);
        Ok(())
    }
    pub fn disconnect(&mut self, c: &Cable) -> bool {
        if let Some(i) = self.cables.iter().position(|v| v == c) {
            self.cables.remove(i);
            true
        } else {
            false
        }
    }
    pub fn duplicate(&mut self, ids: &[String]) -> Vec<String> {
        let originals: Vec<_> = self
            .modules
            .iter()
            .filter(|m| ids.contains(&m.id))
            .cloned()
            .collect();
        let cables = self.cables.clone();
        let mut pairs = vec![];
        for m in originals {
            let id = self.add(m.spec.kind, [m.at[0] + 24.0, m.at[1] + 24.0]);
            self.module_mut(&id).unwrap().values = m.values;
            pairs.push((m.id, id));
        }
        for c in cables {
            let a = pairs.iter().find(|(old, _)| old == &c.from.module);
            let b = pairs.iter().find(|(old, _)| old == &c.to.module);
            if let (Some(a), Some(b)) = (a, b) {
                self.cables.push(Cable {
                    from: Port {
                        module: a.1.clone(),
                        port: c.from.port,
                    },
                    to: Port {
                        module: b.1.clone(),
                        port: c.to.port,
                    },
                });
            }
        }
        pairs.into_iter().map(|(_, new)| new).collect()
    }
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        if !valid_id(new) {
            return Err("id must start with a lowercase ASCII letter and contain lowercase letters, digits, _ or -".into());
        }
        if old != new && self.module(new).is_some() {
            return Err(format!("duplicate id {new:?}; choose an unused id"));
        }
        self.module_mut(old)
            .ok_or_else(|| format!("unknown module {old:?}"))?
            .id = new.into();
        for c in &mut self.cables {
            for p in [&mut c.from, &mut c.to] {
                if p.module == old {
                    p.module = new.into();
                }
            }
        }
        Ok(())
    }
    pub fn set_value(&mut self, id: &str, param: usize, value: f32) {
        if let Some(m) = self.module_mut(id)
            && let Some(p) = m.spec.params.get(param)
        {
            m.values[param] = p.clamp(value);
        }
    }
    pub fn feedback_cables(&self) -> Vec<bool> {
        fn visit(p: &Patch, i: usize, state: &mut [u8], flags: &mut [bool]) {
            state[i] = 1;
            for (ci, c) in p
                .cables
                .iter()
                .enumerate()
                .filter(|(_, c)| c.from.module == p.modules[i].id)
            {
                if let Some(j) = p.modules.iter().position(|m| m.id == c.to.module) {
                    if state[j] == 1 {
                        flags[ci] = true;
                    } else if state[j] == 0 {
                        visit(p, j, state, flags);
                    }
                }
            }
            state[i] = 2;
        }
        let mut flags = vec![false; self.cables.len()];
        let mut state = vec![0; self.modules.len()];
        for i in 0..state.len() {
            if state[i] == 0 {
                visit(self, i, &mut state, &mut flags);
            }
        }
        flags
    }
    pub fn same_structure(&self, other: &Self) -> bool {
        self.modules.len() == other.modules.len()
            && self.modules.iter().all(|m| {
                other
                    .module(&m.id)
                    .is_some_and(|o| o.spec.kind == m.spec.kind)
            })
            && self.cables.len() == other.cables.len()
            && self.cables.iter().all(|c| other.cables.contains(c))
    }
}
