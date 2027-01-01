//! スキンの folder を読む時の記録: 普通の file は記録に出さずに飛ばし、名の形が合わない folder は 1 行出す。
// 記録の書き先は process に 1 つなので、この file の試験は 1 つだけにする（log.rs と同じ。同じ process のほかの試験と並べて
// 書き先を替えると、callsite が覚えた interest で記録が落ちる）。
// 試験の道具は同期で書く（clippy.toml の断りを、この file だけ外す）。
#![allow(clippy::disallowed_methods)]

use std::io::Write;
use std::sync::{Arc, Mutex};

use lightboard::skins::load;

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn 普通の_file_は_記録に出さずに飛ばし_名の形に合わない_folder_は_記録に_1_行() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let dir = std::env::temp_dir().join(format!("lightboard-skins-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for id in ["ok", "Upper"] {
        std::fs::create_dir_all(dir.join(id)).unwrap();
        std::fs::write(dir.join(id).join("skin.json"), "{}").unwrap();
    }
    std::fs::write(dir.join("README.md"), "# skins").unwrap();
    // file を指す symlink は、普通の file として飛ばさない（辿らずに見るので、警告の 1 行に残る）。
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.join("README.md"), dir.join("linked")).unwrap();
    let skins = load(&dir).await.unwrap();
    let ids: Vec<&str> = skins
        .listing()
        .skins
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids, ["ok"]);
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(!text.contains("README.md"), "{text}");
    assert_eq!(text.matches("Upper").count(), 1, "{text}");
    #[cfg(unix)]
    assert_eq!(text.matches("linked").count(), 1, "{text}");
    // 読めたスキンの行は出る（記録の先が効いている）。
    assert!(text.contains("skin=ok"), "{text}");
}
