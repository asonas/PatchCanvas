//! Ferritron's web file dialogs currently return no selection on macOS.
//! Keep AppKit asynchronous. Never hold a document lock while the panel is open.
use ferritron::InstanceHandle;

pub fn choose(save: bool, me: &InstanceHandle) {
    use block2::RcBlock;
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
    use objc2_foundation::{NSArray, NSString};
    use serde_json::json;
    let Some(shared) = me.shared::<crate::Shared>() else {
        return;
    };
    let Some(main) = MainThreadMarker::new() else {
        me.post(
            json!({"kind":"error","message":"File dialogs require the main thread."}).to_string(),
        );
        return;
    };
    let snap = shared.document.snapshot();
    let panel = if save {
        let p = NSSavePanel::savePanel(main);
        let name = snap
            .file
            .as_ref()
            .and_then(|path| path.file_name())
            .and_then(|s| s.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{}.patch", snap.patch.name));
        p.setNameFieldStringValue(&NSString::from_str(&name));
        p
    } else {
        let p = NSOpenPanel::openPanel(main);
        p.setCanChooseDirectories(false);
        p.setAllowsMultipleSelection(false);
        Retained::into_super(p)
    };
    panel.setTitle(Some(&NSString::from_str(if save {
        "Save Patch"
    } else {
        "Open Patch"
    })));
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[&*NSString::from_str("patch")])));
    let me = me.clone();
    let shared = std::sync::Arc::downgrade(&shared);
    let selected = panel.clone();
    let done = RcBlock::new(move |response: isize| {
        let Some(shared) = shared.upgrade() else {
            return;
        };
        if response != NSModalResponseOK {
            return;
        }
        let Some(path) = selected.URL().and_then(|url| url.path()) else {
            return;
        };
        let path = std::path::PathBuf::from(path.to_string());
        let reply = if shared.document.revision() != snap.revision {
            json!({"kind":"error","message":"The patch changed while the dialog was open. Try again."})
        } else if let Err(message) = crate::bridge::patch_file(&path, save) {
            json!({"kind":"error","message":message})
        } else {
            let result = if save {
                shared.document.save_as(&path)
            } else {
                shared.document.open(&path)
            };
            match result {
                Ok(()) => json!({"kind":if save {"saved"}else{"opened"}}),
                Err(e) => json!({"kind":"error","message":e.en}),
            }
        };
        me.post(reply.to_string());
    });
    panel.beginWithCompletionHandler(&done);
}
