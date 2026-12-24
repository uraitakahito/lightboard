//! 文の言葉の決まり。自分で書いた file だけを見る（上流の定義の写しと、そこから作った client は、上流の字のまま）。
#![allow(clippy::disallowed_methods)]
use std::path::Path;
use std::process::Command;

/// 使わない語と、代わりに使う語（この file が自分で当たらないように、初めの字は番号で書く）。
const WORDS: [(&str, &str); 6] = [
    ("\u{9801}", "ページ"),
    ("\u{53f0}帳", "記録"),
    ("\u{76ee}録", "カタログ"),
    ("\u{30a2}クター", "セッション"),
    ("\u{624b}伝い", "subagent"),
    ("\u{8cbb}え", "使用量"),
];

#[test]
fn 使わないと決めた語を_自分の文に書かない() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let listed = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(listed.status.success(), "{listed:?}");
    let listed = String::from_utf8(listed.stdout).unwrap();
    let own = listed.split('\0').filter(|path| {
        let client = path.starts_with("crates/") && path.contains("-client/");
        !path.is_empty() && !path.starts_with("model/") && !client
    });
    let mut seen = 0;
    let mut found = Vec::new();
    for path in own {
        // 字でない file（図など）は見ない。
        let Ok(text) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        seen += 1;
        for (n, line) in text.lines().enumerate() {
            for (word, instead) in WORDS {
                if line.contains(word) {
                    found.push(format!("{path}:{}: {word} → {instead}", n + 1));
                }
            }
        }
    }
    assert!(seen > 50, "見た file が少なすぎる: {seen}");
    assert_eq!(found, [""; 0]);
}
