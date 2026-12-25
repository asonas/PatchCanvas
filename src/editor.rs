use ferritron::gpu_view::fng::{Color, Rect, Scene};
use ferritron::gpu_view::{FngEditor, Ui};

pub struct Editor;
impl FngEditor for Editor {
    fn new(_ui: &Ui) -> Self {
        Self
    }
    fn draw(&mut self, scene: &mut Scene, ui: &Ui) {
        if let Some(instance) = ui.instance()
            && let Some(shared) = instance.shared::<crate::Shared>()
        {
            let _ = shared.sync_restore(instance);
            shared.document.poll_file();
            shared.link.collect();
        }
        scene.fill_rect(
            Rect::new(0.0, 0.0, ui.width() as f32, ui.height() as f32),
            Color::hex(0x1b1c20),
        );
    }
}
