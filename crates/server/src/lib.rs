//! lightboard の server。画面を配り、上流から読んだ物を画面に渡す（data は持たない）。

/// この server の版（`Cargo.toml` の workspace の版）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
