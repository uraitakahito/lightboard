//! 相関図で選んだ物のパネル。
use std::collections::HashMap;

use lightboard_core::graph::lanes::Edge;
use lightboard_core::graph::panel::{
    CompactWindow, DEFAULT_COMPACT_WINDOW, Family, Relative, Setting, compact_window, family,
    mark_mismatches,
};

fn edges(edges: &[(&str, &str, &str)]) -> Vec<Edge> {
    let edge = |&(from, kind, to): &(&str, &str, &str)| Edge {
        id: format!("{from}-{to}"),
        kind: kind.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
    };
    edges.iter().map(edge).collect()
}

/// `me` の家族。人は `pm` だけ。`unknown` は、記録が見つからない。
fn of_me(of: &[(&str, &str, &str)]) -> Family {
    let names = ["pm", "tpm", "swe.1", "me", "child", "next"];
    let kind = |name| if name == "pm" { "human" } else { "ai" };
    let names = names.map(|name| (name.to_owned(), (format!("{name}!"), kind(name).to_owned())));
    family("me", &edges(of), &HashMap::from(names))
}

fn ids(relatives: &[Relative]) -> Vec<(&str, &str)> {
    let ids = relatives.iter();
    ids.map(|r| (r.id.as_str(), r.link.as_str())).collect()
}

#[test]
fn 起こした人を_根から並べ_起こした物と_継いだ物を分ける() {
    let family = of_me(&[
        ("tpm", "launched", "me"),
        ("swe.1", "continued", "me"),
        ("someone", "launched", "pm"),
        ("pm", "launched", "tpm"),
        ("me", "launched", "child"),
        ("me", "launched", "unknown"),
        ("me", "continued", "next"),
    ]);
    // 継いだ線より、起こした線を上る。人で止まる。
    assert_eq!(
        ids(&family.ancestors),
        [("pm", "launched"), ("tpm", "launched")]
    );
    assert_eq!(family.ancestors[0].name.as_deref(), Some("pm!"));
    assert_eq!(family.ancestors[0].kind.as_deref(), Some("human"));
    assert_eq!(
        ids(&family.children),
        [("child", "launched"), ("unknown", "launched")]
    );
    assert_eq!(family.children[1].name, None);
    assert_eq!(ids(&family.before), [("swe.1", "continued")]);
    assert_eq!(ids(&family.after), [("next", "continued")]);
}

#[test]
fn 起こした線が無ければ_継いだ線を上り_輪になっても止まる() {
    let family = of_me(&[
        ("swe.1", "continued", "me"),
        ("tpm", "launched", "swe.1"),
        ("me", "launched", "tpm"),
    ]);
    assert_eq!(
        ids(&family.ancestors),
        [("tpm", "launched"), ("swe.1", "continued")]
    );
    assert_eq!(of_me(&[]), Family::default());
}

#[test]
fn 指定と違う_実際の行に_印を付ける() {
    let setting = |source: &str, effort: &str| Setting {
        at: 0,
        model: "m".to_owned(),
        effort: effort.to_owned(),
        source: source.to_owned(),
        mismatch: false,
        skewed: false,
    };
    let mut settings = [
        // 指定の前の行は、比べる物が無い。
        setting("observed", "low"),
        setting("requested", "high"),
        setting("observed", "medium"),
        setting("observed", "high"),
        setting("requested", "low"),
        setting("observed", "high"),
    ];
    mark_mismatches(&mut settings);
    assert_eq!(
        settings.map(|s| s.mismatch),
        [false, false, true, false, false, true]
    );
}

#[test]
fn 圧縮の窓は_claude_code_のセッションだけ_ラベルが読めなければ既定() {
    let labels = |value: Option<&str>| {
        let label = value.map(|value| ("tpm.compact-window".to_owned(), value.to_owned()));
        label
            .into_iter()
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let set = |tokens| Some(CompactWindow { tokens, set: true });
    let default = Some(CompactWindow {
        tokens: DEFAULT_COMPACT_WINDOW,
        set: false,
    });
    assert_eq!(DEFAULT_COMPACT_WINDOW, 400_000);
    assert_eq!(
        compact_window(Some("claude"), &labels(Some("300000"))),
        set(300_000)
    );
    assert_eq!(
        compact_window(Some("claude"), &labels(Some(" 250000 "))),
        set(250_000)
    );
    for unread in [
        None,
        Some(""),
        Some("40万"),
        Some("0"),
        Some("-1"),
        Some("1.5e5"),
    ] {
        assert_eq!(
            compact_window(Some("claude"), &labels(unread)),
            default,
            "{unread:?}"
        );
    }
    // Codex と、CLI の分からないセッションには、Claude Code の窓が当たらない。
    for cli in [Some("codex"), Some("other"), None] {
        assert_eq!(
            compact_window(cli, &labels(Some("300000"))),
            None,
            "{cli:?}"
        );
    }
}
