//! 答えの型と、純な計算。server と画面の両方が使う。
//!
//! ここには、native でも WebAssembly でも build できる物だけを置く（HTTP・時計・file には触れない）。

pub mod axis;
pub mod board;
pub mod clock;
pub mod exchanges;
pub mod find;
pub mod four_keys;
pub mod graph;
pub mod home;
pub mod links;
pub mod messages;
pub mod number;
pub mod org;
pub mod pages;
pub mod period;
pub mod problem;
pub mod query;
pub mod routes;
pub mod rows;
pub mod screen;
pub mod section;
pub mod tasks;
pub mod text;
pub mod upload;
pub mod usage;
