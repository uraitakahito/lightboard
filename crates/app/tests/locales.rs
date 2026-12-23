//! 訳の file（`locales/*.ftl`）と、code が引く鍵の突き合わせ。
//!
//! - どの言語の file も、同じ鍵と、鍵ごとに同じ変数の名を持つ。
//! - 画面の code が `t("…")`・`t_with("…", …)` で引く鍵と、server の code が `Text::new("…")` で書く鍵が、file に在る。
//!   file に在る鍵は、どこかの code が使う。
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

/// `call`（`t(` など。前が名の字でない所）の初めの引数の、字の鍵。
fn keys(source: &str, call: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (at, _) in source.match_indices(call) {
        let before = source[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') || source[..at].ends_with("fn ")
        {
            continue;
        }
        let argument = source[at + call.len()..].trim_start();
        let key = argument
            .strip_prefix('"')
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_else(|| {
                let shown: String = argument.chars().take(40).collect();
                panic!("{call} の鍵が字でない: {shown}")
            });
        found.insert(key.to_owned());
    }
    found
}

#[test]
fn どの言語も_同じ鍵と_同じ変数を持つ() {
    assert_eq!(messages("ja"), messages("en"));
}

#[test]
fn code_が使う鍵と_訳の_file_の鍵が_過不足なく合う() {
    let app = code(&crates().join("app/src"));
    let server = code(&crates().join("server/src"));
    let mut used = BTreeSet::new();
    for call in ["t(", "t_with("] {
        used.extend(keys(&app, call));
    }
    for source in [&app, &server] {
        used.extend(keys(source, "Text::new("));
    }
    let defined: BTreeSet<String> = messages("ja").into_keys().collect();
    let missing: Vec<_> = used.difference(&defined).collect();
    let unused: Vec<_> = defined.difference(&used).collect();
    assert!(missing.is_empty(), "訳が無い鍵: {missing:?}");
    assert!(unused.is_empty(), "使わない鍵: {unused:?}");
}
