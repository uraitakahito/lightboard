//! lightboard の画面（egui）。WebAssembly にして、server が配る。
mod app;
mod chart;
mod feed;
mod four_keys;
pub mod i18n;
mod link;
pub mod list;
#[cfg(target_arch = "wasm32")]
mod live;
mod messages;
mod pages;
mod parts;
mod period;
mod remote;
pub mod scene;
mod table;
mod task;
mod tasks;
pub mod theme;
mod tracks;
mod usage;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect, Notice};
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
