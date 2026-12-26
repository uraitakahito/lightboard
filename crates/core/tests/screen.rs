//! 画面と、その URL の path。
use lightboard_core::screen::{Screen, Topic};

#[test]
fn path_から画面を決め_同じ_path_に戻る() {
    // 置いたページやほかの道具に書かれた URL を生かすので、path は替えない。
    for (path, screen) in [
        ("/", Screen::Home),
        ("/board", Screen::Board),
        ("/graph/network", Screen::Network),
        ("/messages", Screen::Messages),
        ("/messages/tasks", Screen::Tasks),
        ("/messages/tasks/EA-1", Screen::Task("EA-1".to_owned())),
        (
            "/messages/tasks/roster_330",
            Screen::Task("roster_330".to_owned()),
        ),
        ("/pages/", Screen::Pages),
        ("/settings/sound", Screen::Settings(Topic::Sound)),
        ("/settings/language", Screen::Settings(Topic::Language)),
        ("/settings/look", Screen::Settings(Topic::Look)),
        ("/settings/board", Screen::Settings(Topic::Board)),
        ("/settings/saved", Screen::Settings(Topic::Saved)),
        ("/settings/about", Screen::Settings(Topic::About)),
    ] {
        assert_eq!(Screen::parse(path), Some(screen.clone()), "{path}");
        assert_eq!(screen.path(), path);
    }
    // 設定は、分類を書かなければ音。
    assert_eq!(
        Screen::parse("/settings"),
        Some(Screen::Settings(Topic::Sound))
    );
}

#[test]
fn 画面でない_path_は_決めない() {
    for path in [
        "",
        "/usage",
        // 使用量の画面は token-usage-view へ移した（server が送る）。
        "/usage/",
        "/pages",
        "/messages/",
        "/messages/tasks/",
        "/messages/tasks/a/b",
        "/messages/tasks/..",
        "/messages/tasks/%E3%81%82",
        "/api/home",
        "/static/boot.js",
        "/no/such",
        "/settings/",
        "/settings/no-such",
    ] {
        assert_eq!(Screen::parse(path), None, "{path}");
    }
    let long = format!("/messages/tasks/{}", "a".repeat(129));
    assert_eq!(Screen::parse(&long), None);
}
