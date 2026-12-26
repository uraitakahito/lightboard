//! 本物の binary（lightboard-server）を空いた port で起こし、生の HTTP/1.1 で叩く。
// 試験の道具は同期で書く（async の中ではないので、糸を塞いでも困らない）。
#![allow(clippy::disallowed_methods)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const NEEDED: [(&str, &str); 4] = [
    ("LIGHTBOARD_LISTEN", "127.0.0.1:0"),
    ("LIGHTBOARD_CASTLIST_URL", "http://127.0.0.1:1"),
    ("LIGHTBOARD_MESSAGE_RECORDS_URL", "http://127.0.0.1:1"),
    ("LIGHTBOARD_ARTIFACT_SHELF_URL", "http://127.0.0.1:2"),
];

/// 起こす命令（外の `LIGHTBOARD_…` は渡さない）。
fn command(env: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lightboard-server"));
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("LIGHTBOARD_")) {
        command.env_remove(name);
    }
    command.envs(env.iter().copied());
    command
}

/// 落とす時に止める。
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn 起きた行に_port_を出し_答え_止める合図で終わる() {
    let mut child = command(&NEEDED).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut server = Server(child);
    let line = lines.next().unwrap().unwrap();
    let port: u16 = line
        .split_whitespace()
        .find_map(|word| word.strip_prefix("listen=127.0.0.1:"))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("起きた行に port が無い: {line}"));
    assert!(line.contains("castlist=http://127.0.0.1:1"), "{line}");
    assert!(line.contains("actions-stopwatch=-"), "{line}");

    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");

    let pid = server.0.id().to_string();
    assert!(Command::new("kill").arg(pid).status().unwrap().success());
    let started = Instant::now();
    let status = loop {
        if let Some(status) = server.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "合図の後 10 秒で終わらない"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status}");
    let rest: Vec<String> = lines.map_while(Result::ok).collect();
    assert!(
        rest.iter().any(|l| l.contains("signal SIGTERM")),
        "{rest:?}"
    );
}

#[test]
fn 要る設定が無ければ_名を出して_起きない() {
    let output = command(&NEEDED[..3]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("LIGHTBOARD_ARTIFACT_SHELF_URL"), "{stdout}");
}

#[test]
fn 引数は受けず_使い方を出す() {
    let output = command(&NEEDED).arg("--help").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("LIGHTBOARD_"));
}
