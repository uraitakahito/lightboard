//! 図を、egui の枠の中に描く（ブラウザの時だけ）。
use std::sync::Arc;

use eframe::egui_wgpu::{self, wgpu};
use egui::epaint::ViewportInPixels;

use super::gpu::Gpu;
use super::{Frost, Scene, View};

/// eframe の描き手に、図の描き手を置く（起こす時に 1 度）。
pub fn install(state: &egui_wgpu::RenderState) {
    let gpu = Gpu::new(&state.adapter, &state.device, state.target_format);
    let mut renderer = state.renderer.write();
    renderer
        .callback_resources
        .insert(Held { gpu, scene: None });
}

/// 絵を手放す（図の画面を離れた時に）。
pub fn release(state: &egui_wgpu::RenderState) {
    let mut renderer = state.renderer.write();
    if let Some(held) = renderer.callback_resources.get_mut::<Held>() {
        held.gpu.release();
    }
}

struct Held {
    gpu: Gpu,
    /// GPU に在る物。
    scene: Option<Arc<Scene>>,
}

/// 図の 1 枚。`scene` が、前に描いた物と別の物の時だけ、GPU に送り直す。
pub struct Frame {
    pub view: View,
    pub scene: Arc<Scene>,
    pub time: f32,
    /// 図の上の板（無ければ空）。
    pub frost: Frost,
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
            let same = |scene: &Arc<Scene>| Arc::ptr_eq(scene, &self.scene);
            if !held.scene.as_ref().is_some_and(same) {
                held.gpu.place(device, queue, &self.scene);
                held.scene = Some(self.scene.clone());
            }
            // egui が写す先と同じ丸め方で、1 画素もずらさない。
            let onto = ViewportInPixels::from_points(
                &self.view.rect,
                screen.pixels_per_point,
                screen.size_in_pixels,
            );
            let size = [onto.width_px, onto.height_px].map(|n| u32::try_from(n).unwrap_or(0));
            held.gpu.draw(
                device,
                queue,
                encoder,
                &self.view,
                size,
                self.time,
                &self.frost,
            );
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
