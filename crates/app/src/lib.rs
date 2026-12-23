//! lightboard の画面（egui）。WebAssembly にして、server が配る。
mod app;
pub mod i18n;
mod link;
mod remote;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect};
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
