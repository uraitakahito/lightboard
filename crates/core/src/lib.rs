//! 答えの型と、純な計算。server と画面の両方が使う。
//!
//! ここには、native でも WebAssembly でも build できる物だけを置く（HTTP・時計・file には触れない）。

pub mod home;
pub mod links;
pub mod problem;
pub mod screen;
pub mod section;
pub mod text;
