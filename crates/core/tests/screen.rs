//! 画面と、その URL の path。
use lightboard_core::screen::Screen;

#[test]
fn path_から画面を決め_同じ_path_に戻る() {
    // path は callboard の物を継ぐ（roster の命令・置いたページに書かれた URL を、そのまま生かす）。
    for (path, screen) in [
        ("/", Screen::Home),
        ("/board", Screen::Board),
        ("/graph/network", Screen::Network),
        ("/usage/", Screen::Usage),
        ("/four-keys/", Screen::FourKeys),
        ("/messages", Screen::Messages),
        ("/messages/tasks", Screen::Tasks),
        ("/messages/tasks/AI-82", Screen::Task("AI-82".to_owned())),
        (
            "/messages/tasks/roster_330",
            Screen::Task("roster_330".to_owned()),
        ),
        ("/pages/", Screen::Pages),
    ] {
        assert_eq!(Screen::parse(path), Some(screen.clone()), "{path}");
        assert_eq!(screen.path(), path);
    }
}

#[test]
fn 画面でない_path_は_決めない() {
    for path in [
        "",
        "/usage",
        "/pages",
        "/messages/",
        "/messages/tasks/",
        "/messages/tasks/a/b",
        "/messages/tasks/..",
        "/messages/tasks/%E3%81%82",
        "/api/home",
        "/static/boot.js",
        "/no/such",
    ] {
        assert_eq!(Screen::parse(path), None, "{path}");
    }
    let long = format!("/messages/tasks/{}", "a".repeat(129));
    assert_eq!(Screen::parse(&long), None);
}
