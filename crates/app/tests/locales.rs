//! 訳の file（`locales/*.ftl`）と、code が引く鍵の突き合わせ。
//!
//! - どの言語の file も、同じ鍵と、鍵ごとに同じ変数の名を持つ。
//! - 画面の code が `t("…")`・`t_with("…", …)` で引く鍵と、どの crate の code が `Text::new("…")` で書く鍵も、file に在り、
//!   渡す変数の名が、訳の使う名と合う。file に在る鍵は、どこかの code が使う。
//! - 鍵は、いつも字で書く（変数で渡すと、ここで拾えず、抜けが黙って通る）。
// 試験の道具なので、file を同期で読む。
#![allow(clippy::disallowed_methods)]
#![cfg(not(target_arch = "wasm32"))]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};

type Messages = BTreeMap<String, BTreeSet<String>>;

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// 訳の file の鍵と、その字が使う変数の名。
fn messages(lang: &str) -> Messages {
    let path = crates().join(format!("app/locales/{lang}.ftl"));
    let source = std::fs::read_to_string(path).unwrap();
    let resource = fluent_syntax::parser::parse(source.as_str())
        .unwrap_or_else(|(_, errors)| panic!("{lang}.ftl: {errors:?}"));
    resource
        .body
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Message(message) => {
                let mut names = BTreeSet::new();
                variables(message.value.as_ref()?, &mut names);
                Some((message.id.name.to_owned(), names))
            }
            _ => None,
        })
        .collect()
}

fn variables(pattern: &Pattern<&str>, names: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        let PatternElement::Placeable { expression } = element else {
            continue;
        };
        let inline = match expression {
            Expression::Inline(inline) => inline,
            Expression::Select { selector, variants } => {
                for variant in variants {
                    variables(&variant.value, names);
                }
                selector
            }
        };
        if let InlineExpression::VariableReference { id } = inline {
            names.insert(id.name.to_owned());
        }
    }
}

/// `dir` の下の Rust の code を、つなげて返す（`//` の行は除く）。
fn code(dir: &Path) -> String {
    let mut out = String::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out += &code(&path);
        } else if path.extension().is_some_and(|e| e == "rs") {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                if !line.trim_start().starts_with("//") {
                    out += line.trim();
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// `source` の `at`（開きかっこの次）から、対になる閉じかっこの前まで。字の中のかっこは数えない。
fn inside(source: &str, at: usize) -> &str {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in source[at..].char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' if depth == 0 => return &source[at..at + i],
            ')' => depth -= 1,
            _ => {}
        }
    }
    panic!("閉じかっこが無い");
}

/// 初めの字（`"…"`）の中身。
fn quoted(text: &str) -> Option<&str> {
    text.trim_start().strip_prefix('"')?.split('"').next()
}

/// `call`（`t(` など。前が名の字でない所）が使う鍵と、渡す変数の名。変数は、`t_with` では名と値の組から、
/// `Text::new` では、後ろに続く `.with("…", …)` から拾う。
fn calls(source: &str, call: &str) -> Vec<(String, BTreeSet<String>)> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices(call) {
        let before = source[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') || source[..at].ends_with("fn ")
        {
            continue;
        }
        let start = at + call.len();
        let arguments = inside(source, start);
        let key = quoted(arguments).unwrap_or_else(|| {
            let shown: String = arguments.chars().take(40).collect();
            panic!("{call} の鍵が字でない: {shown}")
        });
        let mut names: BTreeSet<String> = arguments
            .match_indices('(')
            .filter_map(|(i, _)| {
                // 組の初めの字（後ろに `,` が続く）。行に分けた組も拾う。
                let name = quoted(&arguments[i + 1..])?;
                let rest = arguments[i + 1..].trim_start();
                rest[name.len() + 2..].starts_with(',').then_some(name)
            })
            .map(str::to_owned)
            .collect();
        let mut end = start + arguments.len() + 1;
        while let Some(rest) = source[end..].trim_start().strip_prefix(".with(") {
            let start = source.len() - rest.len();
            let arguments = inside(source, start);
            names.extend(quoted(arguments).map(str::to_owned));
            end = start + arguments.len() + 1;
        }
        found.push((key.to_owned(), names));
    }
    found
}

#[test]
fn どの言語も_同じ鍵と_同じ変数を持つ() {
    assert_eq!(messages("ja"), messages("en"));
}

#[test]
fn code_が使う鍵と変数が_訳の_file_の物と_過不足なく合う() {
    let app = code(&crates().join("app/src"));
    let others = ["core/src", "server/src"].map(|dir| code(&crates().join(dir)));
    let mut used = Vec::new();
    for call in ["t(", "t_with("] {
        used.extend(calls(&app, call));
    }
    for source in others.iter().chain([&app]) {
        used.extend(calls(source, "Text::new("));
    }
    let defined = messages("ja");
    for (key, names) in &used {
        let expected = defined
            .get(key)
            .unwrap_or_else(|| panic!("訳が無い鍵: {key}"));
        assert_eq!(names, expected, "{key} の変数");
    }
    let used: BTreeSet<&String> = used.iter().map(|(key, _)| key).collect();
    let unused: Vec<_> = defined.keys().filter(|key| !used.contains(key)).collect();
    assert!(unused.is_empty(), "使わない鍵: {unused:?}");
}
