//! 図を、画面に描ける点の並びにする（wasm の時だけ）。解くのも縮めるのも、ブラウザがする。
use egui::{ColorImage, vec2};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, ColorSpaceConversion, ImageBitmap, ImageBitmapOptions, OffscreenCanvas,
    OffscreenCanvasRenderingContext2d, PremultiplyAlpha, Response,
};

use crate::model::Pixels;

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

/// 置物のモデルの絵の byte を解く。1 辺が `most` を越えれば、形を保って縮める。値は、絵に付いた色の決まり（色の profile）で
/// 直さない（粗さ・凹凸の絵は、値をそのまま使うため）。
pub async fn pixels(bytes: &[u8], media: &str, most: u32) -> Result<Pixels, JsValue> {
    let window = web_sys::window().ok_or("window が無い")?;
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let kind = BlobPropertyBag::new();
    kind.set_type(media);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &kind)?;
    let options = ImageBitmapOptions::new();
    options.set_color_space_conversion(ColorSpaceConversion::None);
    options.set_premultiply_alpha(PremultiplyAlpha::None);
    let bitmap = window.create_image_bitmap_with_blob_and_image_bitmap_options(&blob, &options)?;
    let bitmap: ImageBitmap = JsFuture::from(bitmap).await?.dyn_into()?;
    let drawn = draw(&bitmap, [most; 2]);
    bitmap.close();
    let (size, rgba) = drawn?;
    Ok(Pixels { size, rgba })
}

fn shrink(bitmap: &ImageBitmap, most: [u32; 2]) -> Result<ColorImage, JsValue> {
    let (size, rgba) = draw(bitmap, most)?;
    let whole = vec2(bitmap.width() as f32, bitmap.height() as f32);
    let size = size.map(|n| n as usize);
    Ok(ColorImage::from_rgba_unmultiplied(size, &rgba).with_source_size(whole))
}

/// 形を保って `most` に収まる大きさに描いた、その大きさと画素（赤・緑・青・濃さ。濃さは掛けていない）。
fn draw(bitmap: &ImageBitmap, most: [u32; 2]) -> Result<([u32; 2], Vec<u8>), JsValue> {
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
    Ok(([width as u32, height as u32], data.data().0))
}
