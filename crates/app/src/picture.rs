//! 図を、画面に描ける点の並びにする（wasm の時だけ）。解くのも縮めるのも、ブラウザがする。
use egui::{ColorImage, vec2};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, ImageBitmap, OffscreenCanvas, OffscreenCanvasRenderingContext2d, Response};

/// `url` の図を読む。
pub async fn fetch(url: &str, most: [u32; 2]) -> Result<ColorImage, JsValue> {
    let window = web_sys::window().ok_or("window が無い")?;
    let response: Response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Err(format!("{} が返った", response.status()).into());
    }
    let blob: Blob = JsFuture::from(response.blob()?).await?.dyn_into()?;
    read(&blob, most).await
}

/// `blob` の図を、形を保って、`most`（幅と高さの点の数）に収まる大きさに縮める。
/// 元の大きさは、`source_size` に入れる。
pub async fn read(blob: &Blob, most: [u32; 2]) -> Result<ColorImage, JsValue> {
    let window = web_sys::window().ok_or("window が無い")?;
    let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(blob)?).await?;
    let bitmap: ImageBitmap = bitmap.dyn_into()?;
    let shrunk = shrink(&bitmap, most);
    bitmap.close();
    shrunk
}

fn shrink(bitmap: &ImageBitmap, most: [u32; 2]) -> Result<ColorImage, JsValue> {
    let (width, height) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
    let scale = (f64::from(most[0]) / width)
        .min(f64::from(most[1]) / height)
        .min(1.0);
    // 細長い図でも、1 点は残す。
    let side = |length: f64| (length * scale).round().max(1.0);
    let (width, height) = (side(width), side(height));
    let canvas = OffscreenCanvas::new(width as u32, height as u32)?;
    let context: OffscreenCanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or("2d の canvas が無い")?
        .dyn_into()?;
    context.draw_image_with_image_bitmap_and_dw_and_dh(bitmap, 0.0, 0.0, width, height)?;
    let data = context.get_image_data(0.0, 0.0, width, height)?;
    let size = [width as usize, height as usize];
    let whole = vec2(bitmap.width() as f32, bitmap.height() as f32);
    Ok(ColorImage::from_rgba_unmultiplied(size, &data.data()).with_source_size(whole))
}
