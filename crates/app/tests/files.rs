//! ページの画面の、Key の file と、上げる窓。data は作り物。
mod common;

use std::sync::Arc;

use common::{answer_fetch, harness};
use egui::{ColorImage, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightboard_app::{App, Effect, Failure, Lang, Notice};
use lightboard_core::pages::{File, FileType, Files, Pages};
use lightboard_core::problem::Problem;
use lightboard_core::section::Section;
use lightboard_core::text::Text;

const SEARCH: &str = "?project=garden&key=T-7";
const API: &str = "/api/pages?project=garden&key=T-7";

fn file(name: &str, media: &str) -> File {
    File {
        path: format!("/garden/T-7/files/{name}"),
        name: name.to_owned(),
        media: media.to_owned(),
        size: 2048,
        role: "gardener".to_owned(),
        created_at: 1_795_300_000_000,
        sender: None,
    }
}

fn files(files: Vec<File>) -> Files {
    let kind = |ext: &str, media: &str| FileType {
        ext: ext.to_owned(),
        media: media.to_owned(),
    };
    Files {
        files,
        cut: false,
        types: vec![
            kind("png", "image/png"),
            kind("txt", "text/plain"),
            kind("pdf", "application/pdf"),
        ],
        max_bytes: 4096,
    }
}

fn json(files: Option<Section<Files>>) -> Result<Vec<u8>, Failure> {
    let answer = Pages {
        pages: Vec::new(),
        next: None,
        reviews: Section::Ready(Vec::new()),
        counts: None,
        files,
        shrink: None,
    };
    Ok(serde_json::to_vec(&answer).unwrap())
}

/// Key の画面を開く。
fn open(all: Vec<File>) -> Harness<'static, App> {
    open_with(App::new(Lang::Ja, "/pages/", SEARCH), files(all))
}

fn open_with(mut app: App, files: Files) -> Harness<'static, App> {
    answer_fetch(&mut app, API, json(Some(Section::Ready(files))));
    harness(app)
}

fn effects(harness: &mut Harness<'_, App>) -> Vec<Effect> {
    harness.run();
    harness.state_mut().take_effects()
}

fn has(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.query_all_by_label_contains(label).count() > 0
}

fn press(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// 手元の file を選び、中身を渡す。
fn choose(harness: &mut Harness<'_, App>, name: &str, body: &[u8], picture: Option<ColorImage>) {
    let app = harness.state_mut();
    let id = app.chosen(name, body.len() as i64, 0).unwrap();
    app.taken(id, Some(body.to_vec()), picture);
    harness.run();
}

const REVIEWED: &str = "秘密（token・鍵・個人の情報・ほかの人の画面）が写っていないか見た";

/// 確かめた印を付けて送り、頼みの番号と URL・種類・中身を返す。
fn send(harness: &mut Harness<'_, App>) -> (u64, String, String, Arc<Vec<u8>>) {
    press(harness, REVIEWED);
    harness.state_mut().take_effects();
    press(harness, "送る");
    let sent = harness.state_mut().take_effects().into_iter();
    let mut sent = sent.filter_map(|effect| match effect {
        Effect::Upload {
            id,
            url,
            media,
            body,
        } => Some((id, url, media, body)),
        _ => None,
    });
    sent.next().expect("送っていない")
}

/// 並びを読み直していれば、その頼みの番号。
fn read_again(harness: &mut Harness<'_, App>) -> Option<u64> {
    effects(harness)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url == API => Some(fetch.id),
            _ => None,
        })
}

#[test]
fn file_を並べ_図だけ見本を頼み_押すと置き場の物を開く() {
    let mut harness = open(vec![
        file("bed-1.png", "image/png"),
        file("log-1.txt", "text/plain"),
    ]);
    assert!(has(&harness, "この Key の file 2 件"));
    assert!(has(&harness, "2.0 KiB"));
    let image = "/api/artifact-shelf/files/garden/T-7/bed-1.png";
    let asked = |effects: Vec<Effect>| {
        let pictures = effects.into_iter().filter_map(|effect| match effect {
            Effect::Picture(url) => Some(url),
            _ => None,
        });
        pictures.collect::<Vec<_>>()
    };
    let first = asked(harness.state_mut().take_effects());
    assert_eq!(first, [image]);
    // 頼むのは 1 度だけ。読めなくても、頼み直さない。
    harness.state_mut().pictured(image, None);
    assert_eq!(asked(effects(&mut harness)).len(), 0);
    harness.get_by_label("bed-1.png").click();
    let shelf = "http://127.0.0.1:8801/garden/T-7/files/bed-1.png".to_owned();
    assert!(effects(&mut harness).contains(&Effect::Open(shelf)));
}

#[test]
fn 選んだ_file_は_見て印を付けてから送る() {
    let mut harness = open(Vec::new());
    press(&mut harness, "file を上げる…");
    let asked = harness.state_mut().take_effects();
    assert!(asked.contains(&Effect::Choose(".png,.txt,.pdf".to_owned())));

    choose(
        &mut harness,
        "朝の Log.TXT",
        "一行目\n二行目".as_bytes(),
        None,
    );
    assert!(has(
        &harness,
        "朝の Log.TXT（19 B）を、log.txt の名で置きます"
    ));
    assert!(has(&harness, "二行目"));
    // 印を付けるまで、送れない。
    press(&mut harness, "送る");
    assert_eq!(harness.state().status()["upload"], "ready");
    let (id, url, media, body) = send(&mut harness);
    let to = "/api/artifact-shelf/projects/garden/keys/T-7/files?name=log.txt";
    assert_eq!((&*url, &*media), (to, "text/plain"));
    assert_eq!(body.as_slice(), "一行目\n二行目".as_bytes());
    assert_eq!(harness.state().status()["upload"], "sending");
    // 送っている間は、閉じず、ほかの file も受けない。
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state_mut().chosen("a.txt", 1, 0), None);

    let placed = serde_json::to_vec(&file("log-1.txt", "text/plain")).unwrap();
    harness.state_mut().answered(id, Ok(placed));
    assert!(read_again(&mut harness).is_some());
    assert!(has(
        &harness,
        "上げました。ページからは files/log-1.txt で参照します"
    ));
    assert_eq!(harness.state().status()["upload"], "placed");
}

#[test]
fn 見せられない中身は_そう書き_図は見せる() {
    let mut harness = open(Vec::new());
    let unseen = "ここでは中身を見せられません。別に開いて確かめてください";
    choose(&mut harness, "a.pdf", b"%PDF", None);
    assert!(has(&harness, unseen));
    choose(&mut harness, "a.png", b"x", None);
    assert!(has(&harness, unseen));
    let picture = ColorImage::filled([8, 4], egui::Color32::RED);
    choose(&mut harness, "a.png", b"x", Some(picture));
    assert!(!has(&harness, unseen));
    assert!(!has(&harness, "縮めて出しています"));
    // 縮めた図は、そう書く。読む時に縮めた物も。
    let read = ColorImage::filled([8, 4], egui::Color32::RED);
    let read = read.with_source_size(egui::vec2(4000.0, 2000.0));
    for (picture, sides) in [
        (read, "元は 4,000 × 2,000"),
        (
            ColorImage::filled([1900, 100], egui::Color32::RED),
            "元は 1,900 × 100",
        ),
    ] {
        choose(&mut harness, "a.png", b"x", Some(picture));
        assert!(has(&harness, sides), "{sides}");
    }
    // 字は、長い行も切らずに折って出す。頭だけを出したなら、そう書く。
    let mut max = files(Vec::new());
    max.max_bytes = 1024 * 1024;
    let app = App::new(Lang::Ja, "/pages/", SEARCH);
    let mut harness = open_with(app, max);
    for (size, cut) in [(64 * 1024, false), (64 * 1024 + 1, true)] {
        let line = format!("{}終わり", "x".repeat(size - "終わり".len()));
        choose(&mut harness, "a.txt", line.as_bytes(), None);
        assert_eq!(has(&harness, "頭の 64.0 KiB だけです"), cut);
        assert_eq!(has(&harness, "終わり"), !cut);
    }
    // 前に選んだ物の中身が遅れて届いても、替わらない。
    let app = harness.state_mut();
    let old = app.chosen("old.txt", 3, 0).unwrap();
    let new = app.chosen("new.txt", 3, 0).unwrap();
    app.taken(old, Some(b"old".to_vec()), None);
    assert_eq!(app.status()["upload"], "reading");
    app.taken(new, None, None);
    harness.run();
    assert!(has(&harness, "手元の file を読めませんでした"));
}

#[test]
fn 受けない_file_は_読まずに訳を出し_やめられる() {
    let mut harness = open(Vec::new());
    for (name, size, why) in [
        ("a.exe", 1, "上げられるのは png・txt・pdf です"),
        ("a.txt", 0, "中身が空です"),
        (
            "a.txt",
            5000,
            "4.9 KiB は大きすぎます。1 つ 4.0 KiB までです",
        ),
    ] {
        assert_eq!(harness.state_mut().chosen(name, size, 0), None, "{name}");
        harness.run();
        assert!(has(&harness, why), "{why}");
        press(&mut harness, "やめる");
        assert_eq!(harness.state().status()["upload"], "");
    }
}

#[test]
fn 送れなかったら訳を出し_置かれたかもしれない時は_並びを読み直す() {
    let problem = |status: u16| Failure::Answered {
        status,
        body: serde_json::to_vec(&Problem::new(Text::new("files-folder"))).unwrap(),
    };
    let maybe = "置かれたかもしれません。";
    for (failure, unsure) in [
        (problem(415), false),
        (problem(503), true),
        (Failure::Unreachable, true),
    ] {
        let mut harness = open(Vec::new());
        choose(&mut harness, "a.txt", b"x", None);
        let (id, ..) = send(&mut harness);
        harness.state_mut().answered(id, Err(failure));
        let again = read_again(&mut harness);
        assert_eq!(again.is_some(), unsure);
        assert!(has(&harness, "上げられませんでした: "));
        assert_eq!(has(&harness, maybe), unsure);
        // 並びの読み直しに失敗しても、窓と注は残る。
        if let Some(again) = again {
            let failed = Section::Failed(Text::new("upstream-slow"));
            harness.state_mut().answered(again, json(Some(failed)));
            harness.run();
            assert!(has(&harness, "file を読めませんでした: "));
            assert!(has(&harness, maybe));
            // 選び直しもできる（決まりは、前に読めた物）。
            choose(&mut harness, "b.txt", b"y", None);
            assert_eq!(harness.state().status()["upload"], "ready");
            choose(&mut harness, "a.txt", b"x", None);
            press(&mut harness, REVIEWED);
        }
        // 同じ物を、送り直せる。
        press(&mut harness, "送る");
        assert_eq!(harness.state().status()["upload"], "sending");
    }
}

#[test]
fn 一緒に落とした_ほかの_file_は_受けていないと書く() {
    let mut harness = open(Vec::new());
    for (left, told) in [(2, true), (0, false)] {
        harness.state_mut().chosen("a.txt", 1, left).unwrap();
        harness.run();
        let words = "一緒に落とした 2 件は、受けていません";
        assert_eq!(has(&harness, words), told);
    }
}

/// 画面の上に、file を持って来る。
fn bring(harness: &mut Harness<'_, App>) {
    harness.input_mut().hovered_files = vec![egui::HoveredFile::default()];
    // 持って来ている間、egui はずっと描き直す。
    harness.run_steps(3);
}

#[test]
fn file_が置かれた知らせは_今の_key_の物だけ読み直す() {
    let mut harness = open(Vec::new());
    let mut heard = |key: &str| {
        let data = format!(r#"{{"project": "garden", "key": "{key}", "path": "x"}}"#);
        let notice = Notice::Event("file".to_owned(), data);
        harness.state_mut().noticed(notice);
        read_again(&mut harness).is_some()
    };
    assert!(!heard("T-8"));
    assert!(heard("T-7"));
}

#[test]
fn key_を選んでいない画面では_file_を受けない() {
    let mut app = App::new(Lang::Ja, "/pages/", "?project=garden");
    answer_fetch(&mut app, "/api/pages?project=garden", json(None));
    let mut harness = harness(app);
    assert!(!has(&harness, "file を上げる…"));
    assert_eq!(harness.state_mut().chosen("a.txt", 1, 0), None);
    bring(&mut harness);
    assert!(has(
        &harness,
        "project と Key を 1 つずつ選ぶと、file を上げられます"
    ));
    // file だけが読めない時も、ページの一覧は出し、訳を書く。
    let mut app = App::new(Lang::Ja, "/pages/", SEARCH);
    let failed = Section::Failed(Text::new("upstream-slow"));
    answer_fetch(&mut app, API, json(Some(failed)));
    let mut harness = common::harness(app);
    assert!(has(
        &harness,
        "file を読めませんでした: 時間内に答えがありません"
    ));
    assert!(has(&harness, "合うページはありません"));
    // 決まりを 1 度も読めていないので、受けずに、そう書く。
    assert_eq!(harness.state_mut().chosen("a.txt", 1, 0), None);
    harness.run();
    assert!(has(&harness, "まだ読めていないので、今は上げられません"));
}

#[test]
fn 覚えた決まりは_key_を替えても残る() {
    let mut app = App::new(Lang::Ja, "/pages/", SEARCH);
    answer_fetch(&mut app, API, json(Some(Section::Ready(files(Vec::new())))));
    app.moved("/pages/", "?project=garden&key=T-8");
    // T-8 の並びは、まだ読めていない。
    assert!(app.chosen("a.txt", 1, 0).is_some());
}
