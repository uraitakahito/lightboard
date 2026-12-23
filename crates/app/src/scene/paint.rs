//! 図を、egui の枠の中に描く（ブラウザの時だけ）。
use std::sync::Arc;

use eframe::egui_wgpu::{self, wgpu};

use super::gpu::Gpu;
use super::{Scene, View};

/// eframe の描き手に、図の描き手を置く（起こす時に 1 度）。
pub fn install(state: &egui_wgpu::RenderState) {
    let gpu = Gpu::new(&state.adapter, &state.device, state.target_format);
    let mut renderer = state.renderer.write();
    renderer.callback_resources.insert(Held { gpu, version: 0 });
}

struct Held {
    gpu: Gpu,
    /// GPU に在る物の版。
    version: u64,
}

/// 図の 1 枚。`version` が替わった時だけ、物を GPU に送り直す。
pub struct Frame {
    pub view: View,
    pub scene: Arc<Scene>,
    pub version: u64,
    pub time: f32,
}

impl Frame {
    pub fn paint(self, painter: &egui::Painter) {
        let rect = self.view.rect;
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, self));
    }
}

impl egui_wgpu::CallbackTrait for Frame {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(held) = resources.get_mut::<Held>() {
            if held.version != self.version {
                held.gpu.place(device, &self.scene);
                held.version = self.version;
            }
            let size = self.view.rect.size() * screen.pixels_per_point;
            let size = [size.x.round() as u32, size.y.round() as u32];
            held.gpu
                .draw(device, queue, encoder, &self.view, size, self.time);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(held) = resources.get::<Held>() {
            held.gpu.finish(pass);
        }
    }
}
