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
    assert_eq!(settings.four_keys, None);
    assert_eq!(settings.actions_stopwatch, None);
    assert_eq!(settings.links.artifact_shelf, "http://127.0.0.1:8801");
    assert_eq!(settings.links.heptascope, "http://127.0.0.1:8804");
    assert_eq!(settings.links.authzdesk, "http://127.0.0.1:8805");
    // stopwatch-view の link は既定を持たない（無ければ上の帯に出さない）。
    assert_eq!(settings.links.stopwatch_view, None);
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
fn 聞く先が無いか空なら_その名を書いて断る() {
    for (name, _) in NEEDED {
        let error = read(&[(name, "")]).unwrap_err();
        assert!(error.starts_with(name), "{error}");
    }
}

#[test]
fn 任意の聞く先は_書けば読み_形が違えば断る() {
    let settings = read(&[
        ("LIGHTBOARD_FOUR_KEYS_URL", "http://four-keys.box:8080"),
        (
            "LIGHTBOARD_ACTIONS_STOPWATCH_URL",
            "http://actions-stopwatch.box:8809",
        ),
    ])
    .unwrap();
    assert_eq!(
        settings.four_keys.as_deref(),
        Some("http://four-keys.box:8080")
    );
    assert_eq!(
        settings.actions_stopwatch.as_deref(),
        Some("http://actions-stopwatch.box:8809")
    );
    for name in [
        "LIGHTBOARD_FOUR_KEYS_URL",
        "LIGHTBOARD_ACTIONS_STOPWATCH_URL",
    ] {
        let error = read(&[(name, "four-keys.box")]).unwrap_err();
        assert!(error.starts_with(name), "{error}");
    }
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
    // 前の名の行（既定の欄に「（前の名）」）。
    let former: Vec<_> = source
        .lines()
        .filter(|line| line.starts_with("//! | `") && line.contains("（前の名）"))
        .filter_map(|line| line.strip_prefix("//! | `")?.split('`').next())
        .collect();
    assert_eq!(former, lightboard::config::FORMER);
    let mut optional = lightboard::config::OPTIONAL.to_vec();
    let mut listed: Vec<_> = named(false)
        .into_iter()
        .filter(|name| !former.contains(name))
        .collect();
    optional.sort_unstable();
    listed.sort_unstable();
    assert_eq!(listed, optional);
}

#[test]
fn message_records_の聞く先は_新しい名を先に読み_無ければ前の名_どちらも無ければ断る() {
    let (new, old) = ("LIGHTBOARD_MESSAGE_RECORDS_URL", "LIGHTBOARD_PAGETRAY_URL");
    let records = |settings: Settings| settings.message_records;
    // 両方在る: 新しい名。
    let both = read(&[
        (new, "http://message-records.box:8080"),
        (old, "http://pagetray.box:8080"),
    ]);
    assert_eq!(records(both.unwrap()), "http://message-records.box:8080");
    // 新しい名だけ。
    let only_new = read(&[(new, "http://message-records.box:8081")]);
    assert_eq!(
        records(only_new.unwrap()),
        "http://message-records.box:8081"
    );
    // 前の名だけ（新しい名を空にすると、無いのと同じ）。
    let only_old = read(&[(new, ""), (old, "http://pagetray.box:8080/")]);
    assert_eq!(records(only_old.unwrap()), "http://pagetray.box:8080");
    // どちらも無い: 新しい名を書いて断り、前の名も読むと言う。
    let error = read(&[(new, ""), (old, "")]).unwrap_err();
    assert!(error.starts_with(new) && error.contains(old), "{error}");
    // 新しい名が在れば、前の名の形が違っても読まない。
    let ignored = read(&[
        (new, "http://message-records.box:8080"),
        (old, "https://wrong"),
    ]);
    assert!(ignored.is_ok());
}
