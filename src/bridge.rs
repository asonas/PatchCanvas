//! Typed commands and snapshots for the in-process web editor. UI thread only.
use crate::{
    Shared,
    catalogue::{self, CATALOGUE, ParamKind, ParamSpec, PortSpec, Signal},
    document::{Document, Snapshot},
    engine::Trace,
    patch::{Cable, Patch, Port, StateText},
    presets::PRESETS,
};
use ferritron::InstanceHandle;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    sync::{Arc, atomic::Ordering},
};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Command {
    Hello,
    Poll {
        revision: Option<u64>,
    },
    Set {
        id: String,
        params: BTreeMap<String, f32>,
    },
    Move {
        positions: Vec<Position>,
    },
    Add {
        module: String,
        x: f32,
        y: f32,
    },
    Remove {
        ids: Vec<String>,
    },
    Duplicate {
        ids: Vec<String>,
    },
    Rename {
        id: String,
        name: String,
    },
    Connect(Connection),
    Disconnect(Connection),
    Seek {
        id: String,
        step: usize,
    },
    Preset {
        index: usize,
    },
    #[cfg(target_os = "macos")]
    Choose {
        save: bool,
    },
    #[cfg(windows)]
    Open {
        path: std::path::PathBuf,
    },
    #[cfg(windows)]
    SaveAs {
        path: std::path::PathBuf,
    },
    Save,
    Undo,
    Redo,
    Reload,
    New,
    Arrange,
    Begin,
    End,
}

#[derive(Deserialize)]
struct Position {
    id: String,
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct Connection {
    from: String,
    to: String,
    out: String,
    #[serde(rename = "in")]
    input: String,
}

impl Connection {
    fn resolve(self, patch: &Patch) -> Result<Cable, String> {
        let endpoint = |module: String, key: &str, output: bool| {
            let spec = patch
                .module(&module)
                .ok_or_else(|| format!("Unknown module: {module}"))?
                .spec;
            let ports = if output { spec.outputs } else { spec.inputs };
            let port = ports
                .iter()
                .position(|p| p.key == key)
                .ok_or_else(|| format!("Unknown port: {module}.{key}"))?;
            Ok::<_, String>(Port { module, port })
        };
        Ok(Cable {
            from: endpoint(self.from, &self.out, true)?,
            to: endpoint(self.to, &self.input, false)?,
        })
    }
}

fn port_json(port: &PortSpec) -> Value {
    let signal = match port.signal {
        Signal::Audio => "audio",
        Signal::Control => "control",
        Signal::Gate => "gate",
    };
    json!({"key":port.key, "signal":signal})
}

fn parameter_json(p: &ParamSpec) -> Value {
    let mut item = match p.kind {
        ParamKind::Number {
            min,
            max,
            unit,
            step,
            log,
        } => json!({
            "min":min, "max":max, "unit":unit, "step":step, "log":log
        }),
        ParamKind::Choice(choices) => json!({
            "min":0, "max":choices.len()-1, "unit":"", "step":1, "log":false, "choices":choices
        }),
    };
    item["key"] = p.key.into();
    item["name"] = p.name.into();
    item["default"] = p.default.into();
    item
}

fn state(snapshot: &Snapshot, standalone: bool, hello: bool) -> Value {
    let patch = &snapshot.patch;
    let nodes: Vec<_> = patch
        .modules
        .iter()
        .map(|m| {
            let params: Map<_, _> = m
                .spec
                .params
                .iter()
                .zip(&m.values)
                .map(|(p, &v)| (p.key.to_owned(), Value::from(v)))
                .collect();
            json!({"id":m.id, "kind":m.spec.kind, "x":m.at[0], "y":m.at[1], "params":params})
        })
        .collect();
    let links: Vec<_> = patch
        .cables
        .iter()
        .filter_map(|c| {
            let from = patch.module(&c.from.module)?;
            let to = patch.module(&c.to.module)?;
            let output = from.spec.outputs.get(c.from.port)?;
            let input = to.spec.inputs.get(c.to.port)?;
            Some(json!({"from":from.id, "to":to.id, "out":output.key, "in":input.key}))
        })
        .collect();
    let mut data = json!({
        "kind":"state", "standalone":standalone, "revision":snapshot.revision,
        "dirty":snapshot.dirty, "canUndo":snapshot.can_undo, "canRedo":snapshot.can_redo,
        "diskChanged":snapshot.disk_changed, "file":snapshot.file.as_ref().map(|p|p.to_string_lossy()),
        "notice":snapshot.notice.as_ref().map(|n|n.localized("en")), "preset":snapshot.preset,
        "name":patch.name, "nodes":nodes, "links":links
    });
    if hello {
        data["catalog"] = Value::Array(
            CATALOGUE
                .iter()
                .map(|m| {
                    json!({
                        "kind":m.kind, "name":m.title,
                        "inputs":m.inputs.iter().map(port_json).collect::<Vec<_>>(),
                        "outputs":m.outputs.iter().map(port_json).collect::<Vec<_>>(),
                        "params":m.params.iter().map(parameter_json).collect::<Vec<_>>(),
                    })
                })
                .collect(),
        );
        data["presets"] = Value::Array(
            PRESETS
                .iter()
                .map(|p| json!({"id":p.id,"name":p.name.en}))
                .collect(),
        );
    }
    data
}

fn coordinates(x: f32, y: f32) -> Result<[f32; 2], String> {
    // Preserve whole-pixel resolution and a round trip through the TOML integer format.
    if [x, y]
        .iter()
        .all(|v| v.is_finite() && v.abs() <= 16_777_216.0)
    {
        Ok([x, y])
    } else {
        Err("Invalid module position.".into())
    }
}

// Document::edit commits the mutated copy even when its closure returns Err.
// Resolve each batch in full before changing the patch.
fn set_params(patch: &mut Patch, id: &str, params: BTreeMap<String, f32>) -> Result<(), String> {
    let m = patch
        .module_mut(id)
        .ok_or_else(|| format!("Unknown module: {id}"))?;
    let mut values = m.values.clone();
    for (key, value) in params {
        let (index, spec) = m
            .spec
            .params
            .iter()
            .enumerate()
            .find(|(_, p)| p.key == key)
            .ok_or_else(|| format!("Unknown parameter: {id}.{key}"))?;
        let valid = match spec.kind {
            ParamKind::Number { min, max, .. } => (min..=max).contains(&value),
            ParamKind::Choice(options) => {
                value.fract() == 0. && value >= 0. && value < options.len() as f32
            }
        };
        if !valid {
            return Err(format!("Invalid value for {id}.{key}."));
        }
        values[index] = spec.clamp(value);
    }
    m.values = values;
    Ok(())
}

fn move_nodes(patch: &mut Patch, positions: Vec<Position>) -> Result<(), String> {
    let mut targets = BTreeMap::new();
    for pos in positions {
        if patch.module(&pos.id).is_none() {
            return Err(format!("Unknown module: {}", pos.id));
        }
        if targets.insert(pos.id, coordinates(pos.x, pos.y)?).is_some() {
            return Err("A module can only be moved once per command.".into());
        }
    }
    for m in &mut patch.modules {
        if let Some(at) = targets.get(&m.id) {
            m.at = *at;
        }
    }
    Ok(())
}

fn selection(patch: &Patch, ids: &[String]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) || patch.module(id).is_none() {
            return Err(format!("Invalid module selection: {id}"));
        }
    }
    Ok(())
}

pub(crate) fn patch_file(path: &Path, allow_new: bool) -> Result<(), String> {
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("patch"))
    {
        return Err("Choose a .patch file.".into());
    }
    match path.symlink_metadata() {
        Ok(info) if info.is_file() => Ok(()),
        Ok(_) => Err("Choose a regular .patch file.".into()),
        Err(e) if allow_new && e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn new_patch(doc: &Document) -> Result<(), String> {
    let patch = Patch {
        name: "untitled".into(),
        modules: vec![],
        cables: vec![],
    }
    .to_text();
    doc.from_state(
        &StateText {
            baseline: patch.clone(),
            patch,
            file: None,
            dirty: false,
        }
        .encode(),
    )
    .map_err(|e| e.en)
}

// Keep only trace handles between polls. A steady poll needs no document
// serialization, graph lock or traversal of non-sequencer modules.
#[derive(Default)]
struct Bridge {
    traces: Vec<(String, Arc<Trace>)>,
    revision: u64,
    gesture: bool,
}

impl Bridge {
    fn publish(&mut self, shared: &Shared, me: &InstanceHandle, hello: bool) {
        let snapshot = shared.document.snapshot();
        self.traces = snapshot
            .patch
            .modules
            .iter()
            .filter(|m| m.spec.kind == "sequencer")
            .filter_map(|m| {
                shared
                    .link
                    .trace(&m.id, m.spec.kind)
                    .map(|trace| (m.id.clone(), trace))
            })
            .collect();
        self.revision = snapshot.revision;
        me.post(state(&snapshot, shared.standalone.load(Ordering::Acquire), hello).to_string());
    }

    fn poll(&mut self, shared: &Shared, me: &InstanceHandle, revision: Option<u64>) {
        let now = shared.document.revision();
        if revision != Some(now) || self.revision != now {
            self.publish(shared, me, false);
        }
        let mut steps = Map::new();
        for (id, trace) in &self.traces {
            if let Some(activity) = trace.take()
                && activity.show >= 0.
            {
                steps.insert(id.clone(), Value::from(activity.show as usize));
            }
        }
        me.post(json!({
            "kind":"tick", "steps":steps, "peaks":shared.meters.take(), "load":shared.meters.load()
        }).to_string());
    }

    fn finish(&mut self, doc: &Document) {
        if std::mem::take(&mut self.gesture) {
            doc.end_gesture();
        }
    }

    fn handle(&mut self, shared: &Shared, me: &InstanceHandle, text: &str) -> Result<(), String> {
        let cmd: Command =
            serde_json::from_str(text).map_err(|e| format!("Invalid editor command: {e}"))?;
        let doc = &shared.document;
        if matches!(cmd, Command::Hello)
            || me.restore_revision() != shared.restored.load(Ordering::Acquire)
        {
            shared.sync_restore(me).map_err(|e| e.en)?;
        }
        match cmd {
            Command::Hello => {
                // Closing the web view during a drag can lose the final end.
                self.finish(doc);
                self.publish(shared, me, true);
            }
            Command::Poll { revision } => self.poll(shared, me, revision),
            Command::Begin => {
                if !self.gesture {
                    doc.begin_gesture();
                    self.gesture = true;
                }
            }
            Command::End => self.finish(doc),
            Command::Set { id, params } => doc.edit(|p| set_params(p, &id, params))?,
            Command::Move { positions } => doc.edit(|p| move_nodes(p, positions))?,
            Command::Add { module, x, y } => {
                if catalogue::spec(&module).is_none() {
                    return Err(format!("Unknown module type: {module}"));
                }
                let at = coordinates(x, y)?;
                doc.edit(|p| p.add(&module, at));
            }
            Command::Remove { ids } => doc.edit(|p| selection(p, &ids).map(|()| p.remove(&ids)))?,
            Command::Duplicate { ids } => {
                doc.edit(|p| selection(p, &ids).map(|()| p.duplicate(&ids)))?;
            }
            Command::Rename { id, name } => doc.edit(|p| p.rename(&id, &name)).map_err(|e| e.en)?,
            Command::Connect(connection) => doc.edit(|p| {
                let Cable { from, to } = connection.resolve(p)?;
                p.connect(from, to).map_err(|e| e.0.en)
            })?,
            Command::Disconnect(connection) => doc.edit(|p| {
                let cable = connection.resolve(p)?;
                if p.disconnect(&cable) {
                    Ok(())
                } else {
                    Err("This cable is not connected.".to_owned())
                }
            })?,
            Command::Seek { id, step } => {
                if !shared.link.seek(&id, step) {
                    return Err("Choose a sequencer and a step from 0 to 15.".into());
                }
            }
            Command::Preset { index } => {
                if index >= PRESETS.len() {
                    return Err("Unknown preset.".into());
                }
                self.finish(doc);
                doc.preset(index);
            }
            Command::New => {
                self.finish(doc);
                new_patch(doc)?;
            }
            #[cfg(target_os = "macos")]
            Command::Choose { save } => {
                self.finish(doc);
                crate::dialog::choose(save, me);
            }
            #[cfg(windows)]
            Command::Open { path } => {
                patch_file(&path, false)?;
                self.finish(doc);
                doc.open(&path).map_err(|e| e.en)?;
            }
            #[cfg(windows)]
            Command::SaveAs { path } => {
                patch_file(&path, true)?;
                doc.save_as(&path).map_err(|e| e.en)?;
            }
            Command::Save | Command::Reload => {
                let save = matches!(cmd, Command::Save);
                // A restored host state can supply a path independently of the editor.
                // Do not allow a restore to replace it between validation and use.
                let _restore = shared
                    .restore
                    .lock()
                    .map_err(|_| "Cannot access restored patch.")?;
                let path = doc.snapshot().file.ok_or("Choose a .patch file first.")?;
                patch_file(&path, save)?;
                if save { doc.save() } else { doc.reload() }.map_err(|e| e.en)?;
            }
            Command::Undo => {
                self.finish(doc);
                doc.undo();
            }
            Command::Redo => {
                self.finish(doc);
                doc.redo();
            }
            Command::Arrange => doc.edit(crate::layout::arrange),
        }
        Ok(())
    }
}

/// The plugin owns Shared. Do not keep it alive from the instance callback.
pub fn install(instance: &InstanceHandle, shared: &Arc<Shared>) {
    let weak = Arc::downgrade(shared);
    let mut bridge = Bridge::default();
    instance.on_message(move |text, me| {
        if let Some(shared) = weak.upgrade()
            && let Err(message) = bridge.handle(&shared, me, text)
        {
            me.post(json!({"kind":"error","message":message}).to_string());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PatchCanvas;
    use ferritron::testing::Harness;

    fn send(host: &mut Harness<PatchCanvas>, command: Value) -> Vec<Value> {
        host.send_message(&command.to_string())
            .iter()
            .map(|text| serde_json::from_str(text).unwrap())
            .collect()
    }

    #[test]
    fn editor_round_trip_and_undo() {
        let mut host = Harness::<PatchCanvas>::new(48_000., 128);
        let state = send(&mut host, json!({"kind":"hello"})).remove(0);
        assert_eq!(state["catalog"].as_array().unwrap().len(), CATALOGUE.len());
        assert_eq!(state["presets"].as_array().unwrap().len(), PRESETS.len());
        let poll = json!({"kind":"poll","revision":state["revision"]});
        let tick = send(&mut host, poll.clone());
        assert_eq!(tick.len(), 1);
        assert_eq!(tick[0]["kind"], "tick");

        for command in [
            json!({"kind":"new"}),
            json!({"kind":"add","module":"oscillator","x":0,"y":0}),
            json!({"kind":"add","module":"output","x":350,"y":0}),
            json!({"kind":"connect","from":"osc","to":"out","out":"out","in":"left"}),
            json!({"kind":"begin"}),
            json!({"kind":"set","id":"osc","params":{"waveform":1}}),
            json!({"kind":"set","id":"osc","params":{"waveform":3}}),
            json!({"kind":"end"}),
        ] {
            assert!(send(&mut host, command.clone()).is_empty(), "{command}");
        }
        let updates = send(&mut host, poll.clone());
        assert_eq!(updates[0]["kind"], "state");
        assert_eq!(
            updates[0]["nodes"][0]["params"]["waveform"].as_f64(),
            Some(3.)
        );
        assert_eq!(updates[0]["links"][0]["in"], "left");
        assert_eq!(updates[1]["kind"], "tick");
        send(&mut host, json!({"kind":"undo"}));
        let undone = send(&mut host, poll);
        assert_eq!(
            undone[0]["nodes"][0]["params"]["waveform"].as_f64(),
            Some(2.)
        );
        assert_eq!(undone[0]["canRedo"], true);
    }

    #[test]
    fn invalid_batch_leaves_document_unchanged() {
        let mut host = Harness::<PatchCanvas>::new(48_000., 128);
        send(&mut host, json!({"kind":"preset","index":0}));
        let original = send(&mut host, json!({"kind":"hello"}));
        for command in [
            json!({"kind":"move","positions":[{"id":"clock","x":101,"y":55},{"id":"missing","x":0,"y":1}]}),
            json!({"kind":"set","id":"clock","params":{"rate":5,"width":12}}),
            json!({"kind":"set","id":"bass_saw","params":{"waveform":1.25}}),
            json!({"kind":"remove","ids":["clock","missing"]}),
            json!({"kind":"preset","index":PRESETS.len()}),
            json!({"kind":"add","module":"unknown","x":0,"y":0}),
            json!({"kind":"connect","from":"clock","to":"bass_saw","out":"wrong","in":"pitch_cv"}),
            json!({"kind":"seek","id":"bass_line","step":16}),
            json!({"kind":"seek","id":"clock","step":0}),
        ] {
            let result = send(&mut host, command.clone());
            assert_eq!(result[0]["kind"], "error", "{command}");
        }
        assert_eq!(original, send(&mut host, json!({"kind":"hello"})));
        assert!(patch_file(Path::new("wrong.txt"), true).is_err());
        #[cfg(not(windows))]
        for kind in ["open", "saveAs"] {
            assert!(
                serde_json::from_value::<Command>(json!({"kind":kind,"path":"file.patch"}))
                    .is_err()
            );
        }
    }
}
