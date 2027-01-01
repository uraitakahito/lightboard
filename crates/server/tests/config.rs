//! 設定（環境変数）の読み。
use lightboard::config::Settings;

const NEEDED: [(&str, &str); 3] = [
    ("LIGHTBOARD_CASTLIST_URL", "http://castlist.box:8080"),
    (
        "LIGHTBOARD_MESSAGE_RECORDS_URL",
        "http://message-records.box:8080/",
    ),
    (
        "LIGHTBOARD_ARTIFACT_SHELF_URL",
        "http://artifact-shelf.box:8080",
    ),
];

/// 要る物に、`extra` を足して（同じ名なら替えて）読む。
fn read(extra: &[(&str, &str)]) -> Result<Settings, String> {
    Settings::read(|name| {
        extra
            .iter()
            .chain(&NEEDED)
            .find(|(n, _)| *n == name)
            .map(|(_, value)| (*value).to_owned())
    })
}

#[test]
fn 聞く先の_3_つだけを書けば_ほかは既定() {
    let settings = read(&[]).unwrap();
    assert_eq!(settings.listen, "0.0.0.0:8080");
    assert_eq!(settings.castlist, "http://castlist.box:8080");
    // 後ろの / は落とす。
    assert_eq!(settings.message_records, "http://message-records.box:8080");
    assert_eq!(settings.artifact_shelf, "http://artifact-shelf.box:8080");
    assert_eq!(settings.actions_stopwatch, None);
    assert_eq!(settings.links.artifact_shelf, "http://127.0.0.1:8801");
    assert_eq!(settings.links.heptascope, "http://127.0.0.1:8804");
    assert_eq!(settings.links.authzdesk, "http://127.0.0.1:8805");
    // stopwatch-view の link は既定を持たない（無ければ上の帯に出さない）。
    assert_eq!(settings.links.stopwatch_view, None);
    // four-keys-view の link も既定を持たない。
    assert_eq!(settings.links.four_keys_view, None);
    // token-usage-view の link も既定を持たない。
    assert_eq!(settings.links.token_usage_view, None);
    // local-issues-view の link も既定を持たない。
    assert_eq!(settings.links.local_issues_view, None);
    // machine-metrics-view の link も既定を持たない。
    assert_eq!(settings.links.machine_metrics_view, None);
    // resource-scheduler-view の link も既定を持たない。
    assert_eq!(settings.links.resource_scheduler_view, None);
    // glossary-view の link も既定を持たない。
    assert_eq!(settings.links.glossary_view, None);
    assert_eq!(settings.exchanges_since, None);
}

#[test]
fn stopwatch_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_STOPWATCH_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9020/")]).unwrap();
    assert_eq!(
        settings.links.stopwatch_view.as_deref(),
        Some("http://127.0.0.1:9020")
    );
    let error = read(&[(name, "https://127.0.0.1:9020")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn four_keys_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9021/")]).unwrap();
    assert_eq!(
        settings.links.four_keys_view.as_deref(),
        Some("http://127.0.0.1:9021")
    );
    let error = read(&[(name, "https://127.0.0.1:9021")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn token_usage_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9022/")]).unwrap();
    assert_eq!(
        settings.links.token_usage_view.as_deref(),
        Some("http://127.0.0.1:9022")
    );
    let error = read(&[(name, "https://127.0.0.1:9022")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn local_issues_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9023/")]).unwrap();
    assert_eq!(
        settings.links.local_issues_view.as_deref(),
        Some("http://127.0.0.1:9023")
    );
    let error = read(&[(name, "https://127.0.0.1:9023")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn machine_metrics_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9024/")]).unwrap();
    assert_eq!(
        settings.links.machine_metrics_view.as_deref(),
        Some("http://127.0.0.1:9024")
    );
    let error = read(&[(name, "https://127.0.0.1:9024")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn resource_scheduler_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9025/")]).unwrap();
    assert_eq!(
        settings.links.resource_scheduler_view.as_deref(),
        Some("http://127.0.0.1:9025")
    );
    let error = read(&[(name, "https://127.0.0.1:9025")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn glossary_view_の_link_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_GLOSSARY_VIEW_LINK_URL";
    let settings = read(&[(name, "http://127.0.0.1:9026/")]).unwrap();
    assert_eq!(
        settings.links.glossary_view.as_deref(),
        Some("http://127.0.0.1:9026")
    );
    let error = read(&[(name, "https://127.0.0.1:9026")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn 前の_four_keys_の聞く先は_もう読まない() {
    // 1.16.1 までの設定が残っていても、形が違っても、起きて、同じ設定になる。
    let left = read(&[("LIGHTBOARD_FOUR_KEYS_URL", "four-keys.box")]).unwrap();
    assert_eq!(left, read(&[]).unwrap());
}

#[test]
fn 聞く先が無いか空なら_その名を書いて断る() {
    for (name, _) in NEEDED {
        let error = read(&[(name, "")]).unwrap_err();
        assert!(error.starts_with(name), "{error}");
    }
}

#[test]
fn 任意の聞く先は_書けば読み_形が違えば断る() {
    let settings = read(&[(
        "LIGHTBOARD_ACTIONS_STOPWATCH_URL",
        "http://actions-stopwatch.box:8809",
    )])
    .unwrap();
    assert_eq!(
        settings.actions_stopwatch.as_deref(),
        Some("http://actions-stopwatch.box:8809")
    );
    let name = "LIGHTBOARD_ACTIONS_STOPWATCH_URL";
    let error = read(&[(name, "actions-stopwatch.box")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn 聞く先は_http_と_host_と_port_の形だけを受ける() {
    for bad in [
        "https://castlist.box:8080",
        "castlist.box:8080",
        "http://castlist.box",
        "http://castlist.box:8080/api",
        "http://user@castlist.box:8080",
        "http://castlist.box:0",
        "http://castlist.box:70000",
        "http://:8080",
    ] {
        let error = read(&[("LIGHTBOARD_CASTLIST_URL", bad)]).unwrap_err();
        assert!(error.contains(bad), "{error}");
    }
}

#[test]
fn artifact_shelf_と_message_records_に同じ所を書けば断る() {
    // 2 つは別の server。取り違えて書くと、ページの一覧が読めないまま起きてしまう。
    let shelf = "LIGHTBOARD_ARTIFACT_SHELF_URL";
    let error = read(&[(shelf, "http://MESSAGE-RECORDS.box:8080")]).unwrap_err();
    assert!(error.contains("LIGHTBOARD_MESSAGE_RECORDS_URL"), "{error}");
}

#[test]
fn 返事の先を付け始めた時刻は_rfc_3339_で読む() {
    let name = "LIGHTBOARD_EXCHANGES_SINCE";
    let settings = read(&[(name, "2026-11-28T17:00:00+09:00")]).unwrap();
    assert_eq!(settings.exchanges_since, Some(1_795_852_800_000));
    let error = read(&[(name, "2026-11-28")]).unwrap_err();
    assert!(error.starts_with(name), "{error}");
}

#[test]
fn 使い方に出す名は_頭の表の名と合う() {
    let source = include_str!("../src/config.rs");
    let rows = source
        .lines()
        .filter_map(|line| line.strip_prefix("//! | `"));
    let table: Vec<_> = rows
        .map(|row| {
            let name = row.split('`').next().unwrap();
            (name, row.contains("（要る）"))
        })
        .collect();
    let named = |needed: bool| -> Vec<_> {
        let rows = table.iter().filter(|row| row.1 == needed);
        rows.map(|row| row.0).collect()
    };
    assert_eq!(named(true), lightboard::config::NEEDED);
    let mut optional = lightboard::config::OPTIONAL.to_vec();
    let mut listed = named(false);
    optional.sort_unstable();
    listed.sort_unstable();
    assert_eq!(listed, optional);
}

#[test]
fn message_records_の聞く先は_新しい名だけを読み_前の名では起きない() {
    let (new, old) = ("LIGHTBOARD_MESSAGE_RECORDS_URL", "LIGHTBOARD_PAGETRAY_URL");
    let only_new = read(&[(new, "http://message-records.box:8081")]);
    assert_eq!(
        only_new.unwrap().message_records,
        "http://message-records.box:8081"
    );
    // 前の名（message-records の前の名は pagetray）だけでは、新しい名が無いと断る。前の名の値は読まない。
    let error = read(&[(new, ""), (old, "http://pagetray.box:8080")]).unwrap_err();
    assert!(error.starts_with(new), "{error}");
    assert!(!error.contains(old), "{error}");
    // 両方在れば新しい名を読み、前の名の形が違っても見ない。
    let both = read(&[
        (new, "http://message-records.box:8080"),
        (old, "https://wrong"),
    ]);
    assert_eq!(
        both.unwrap().message_records,
        "http://message-records.box:8080"
    );
}

#[test]
fn 組織の段の_project_は_書けば読み_形が違えば断る() {
    let name = "LIGHTBOARD_DIRECTOR_PROJECT";
    assert_eq!(read(&[]).unwrap().org.director, None);
    let settings = read(&[(name, " engineering ")]).unwrap();
    assert_eq!(settings.org.director.as_deref(), Some("engineering"));
    let settings = read(&[(name, "/home/ann/projects/engineering")]).unwrap();
    assert_eq!(
        settings.org.director.as_deref(),
        Some("/home/ann/projects/engineering")
    );
    for wrong in ["a b", "hq;rm", "---", "ほんしゃ"] {
        let error = read(&[(name, wrong)]).unwrap_err();
        assert!(error.starts_with(name), "{wrong}: {error}");
    }
}
