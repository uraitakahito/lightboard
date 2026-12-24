//! lightboard の画面（egui）。WebAssembly にして、server が配る。
mod app;
pub mod board;
mod chart;
#[cfg(target_arch = "wasm32")]
mod chooser;
mod feed;
mod files;
mod four_keys;
#[cfg(target_arch = "wasm32")]
mod frame;
pub mod i18n;
mod link;
pub mod list;
#[cfg(target_arch = "wasm32")]
mod live;
mod messages;
pub mod network;
mod pages;
mod parts;
mod period;
#[cfg(target_arch = "wasm32")]
mod picture;
mod remote;
pub mod scene;
pub mod settings;
pub mod sound;
mod table;
mod task;
mod tasks;
pub mod theme;
mod tracks;
mod unread;
mod usage;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect, Notice, PageView};
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
