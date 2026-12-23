//! lightboard の画面（egui）。WebAssembly にして、server が配る。
mod app;
mod chart;
mod four_keys;
pub mod i18n;
mod link;
pub mod list;
mod messages;
mod parts;
mod period;
mod remote;
mod table;
pub mod theme;
mod usage;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect};
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
