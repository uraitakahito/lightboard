//! ページの画面。data は作り物。
mod common;

use common::{NOW, answer_fetch, harness};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use lightboard_app::{App, Effect, Failure, Lang, Notice};
use lightboard_core::pages::{
    Choice, Counts, Page, Pages, Party, Reply, Review, Sender, Session, Shrink, ShrinkState,
};
use lightboard_core::section::Section;
use lightboard_core::text::Text;

const API: &str = "/api/pages";

fn page(kind: &str, n: u32) -> Page {
    Page {
        path: format!("/garden/T-7/{kind}-{n}.html"),
        project: "garden".to_owned(),
        key: "T-7".to_owned(),
        kind: kind.to_owned(),
        n: n.to_string(),
        title: format!("花壇の {kind} {n}"),
        role: "gardener".to_owned(),
        workspace: String::new(),
        created_at: 1_795_300_000_000,
        sender: None,
        reply: None,
        verdict: None,
        targets: Vec::new(),
    }
}

fn reply(answered: bool, on: Party) -> Option<Reply> {
    Some(Reply { answered, on })
}

fn choice(value: &str, count: i64, note: Option<&str>) -> Choice {
    Choice {
        value: value.to_owned(),
        count,
        note: note.map(str::to_owned),
    }
}

fn counts() -> Counts {
    Counts {
        waiting: 2,
        answered: 5,
        escalated: 1,
        kinds: vec![choice("plan", 8, None), choice("review", 4, None)],
        projects: vec![choice("garden", 30, None)],
        senders: vec![choice("s-1", 3, Some("rose-1"))],
        workspaces: vec![choice("w1", 6, Some("T-7, T-8"))],
        ..Counts::default()
    }
}

fn answer(pages: Vec<Page>, next: Option<&str>) -> Pages {
    Pages {
        pages,
        next: next.map(str::to_owned),
        reviews: Section::Ready(Vec::new()),
        counts: Some(Section::Ready(counts())),
        files: None,
        shrink: None,
    }
}

fn json(answer: &Pages) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(answer).unwrap())
}

/// `search` の画面を開き、`url` の読みに `answer` を渡す。
fn open(search: &str, url: &str, answer: &Pages) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/pages/", search);
    answer_fetch(&mut app, url, json(answer));
    harness(app)
}

fn seen(harness: &Harness<'_, App>, label: &str) -> usize {
    harness.query_all_by_label(label).count()
}

/// 頼まれた事。
fn effects(harness: &mut Harness<'_, App>) -> Vec<Effect> {
    harness.run();
    harness.state_mut().take_effects()
}

fn pushed(harness: &mut Harness<'_, App>) -> Option<String> {
    effects(harness)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Push(url) => Some(url),
            _ => None,
        })
}

/// 押して、移った先の URL。
fn press(harness: &mut Harness<'_, App>, label: &str) -> Option<String> {
    harness.state_mut().take_effects();
    // 帯にも在る物は、列の物（先に描く）を押す。
    harness.get_all_by_label(label).next().unwrap().click();
    pushed(harness)
}

fn hear(harness: &mut Harness<'_, App>, name: &str, data: &str) {
    let notice = Notice::Event(name.to_owned(), data.to_owned());
    harness.state_mut().noticed(notice);
}

#[test]
fn 行に_判定と返事と_見た物と_見たレビューと_送り手を出す() {
    let mut review = page("review", 3);
    review.verdict = Some("concerns".to_owned());
    review.reply = reply(false, Party::Tpm);
    review.targets = vec![
        "/garden/T-7/plan-1.html".to_owned(),
        "https://github.com/o/garden/pull/12".to_owned(),
    ];
    review.sender = Some(Sender {
        reference: "x:1".to_owned(),
        session: Some(Session {
            id: "s-1".to_owned(),
            name: "rose-1".to_owned(),
        }),
    });
    let mut plan = page("plan", 1);
    plan.title = String::new();
    plan.sender = Some(Sender {
        reference: "x:2".to_owned(),
        session: None,
    });
    let mut all = answer(vec![review, plan], None);
    all.counts = None;
    all.reviews = Section::Ready(vec![Review {
        target: "/garden/T-7/plan-1.html".to_owned(),
        path: "/garden/T-7/review-3.html".to_owned(),
        verdict: Some("concerns".to_owned()),
    }]);
    let mut harness = open("", API, &all);
    for (label, n) in [
        ("花壇の review 3", 1),
        ("（題なし）", 1),
        // 行の頭と、見たレビューの link。
        ("review-3", 2),
        // 判定は、日本語の画面でも英語の字。
        ("Concerns", 2),
        // 行の頭と、見た物の link。
        ("plan-1", 2),
        ("garden#12", 1),
        ("上げた", 1),
        ("見た物:", 1),
        ("レビュー:", 1),
        ("rose-1", 1),
        ("送り手は未確認", 1),
        ("これで終わりです", 1),
    ] {
        assert_eq!(seen(&harness, label), n, "{label}");
    }
    assert_eq!(harness.state().status()["pages"], "ready");
    // PR は新しいタブ、送り手は時系列のそのセッション。
    harness.state_mut().take_effects();
    harness.get_by_label("garden#12").click();
    let pr = Effect::Open("https://github.com/o/garden/pull/12".to_owned());
    assert_eq!(effects(&mut harness), [pr]);
    let network = press(&mut harness, "rose-1");
    assert_eq!(network.as_deref(), Some("/timeline?session=s-1"));
}

#[test]
fn 題を押すと_絞りを保って開き_一覧は読み直した行のまま残る() {
    let rows = answer(vec![page("plan", 2), page("plan", 1)], None);
    let mut harness = open("?kind=plan", "/api/pages?kind=plan", &rows);
    let url = press(&mut harness, "花壇の plan 1").unwrap();
    assert_eq!(url, "/pages/?kind=plan&open=%2Fgarden%2FT-7%2Fplan-1.html");
    // 一覧は消えない。開いたページの path と、新しいタブで開く link が出る。
    assert_eq!(seen(&harness, "花壇の plan 2"), 1);
    assert_eq!(seen(&harness, "/garden/T-7/plan-1.html"), 1);
    harness.state_mut().take_effects();
    harness.get_by_label("別のタブで開く").click();
    let tab = Effect::Open("http://127.0.0.1:8801/garden/T-7/plan-1.html".to_owned());
    assert_eq!(effects(&mut harness), [tab]);
    // 本文の枠: 一覧の横に空けた所と、置き場の URL。
    let shelf = "http://127.0.0.1:8801/garden/T-7/plan-1.html";
    let view = harness.state().page_view().unwrap();
    assert_eq!(view.url, shelf);
    let spots = &harness.output().platform_output.embedded_views;
    let title = harness.get_by_label("花壇の plan 2").rect();
    assert!(spots.len() == 1 && spots[0].visible.left() > title.right());
    let closed = press(&mut harness, "← 一覧だけにする");
    assert_eq!(closed.as_deref(), Some("/pages/?kind=plan"));
    harness.run();
    assert_eq!(harness.state().page_view(), None);
    assert!(harness.output().platform_output.embedded_views.is_empty());
}

#[test]
fn 本文の盤は_置き場の_url_を読む前から_同じ幅で出す() {
    let app = App::new(Lang::Ja, "/pages/", "?open=/garden/T-7/plan-1.html");
    let mut harness = harness(app);
    let rows = answer(vec![page("plan", 1)], None);
    answer_fetch(harness.state_mut(), API, json(&rows));
    harness.run();
    let spot = harness.output().platform_output.embedded_views[0].rect;
    assert!(spot.width() > 550.0, "{spot:?}");
}

#[test]
fn 狭い画面では_開いたページだけを出す() {
    let rows = answer(vec![page("plan", 1)], None);
    let mut harness = open("?open=/garden/T-7/plan-1.html", API, &rows);
    assert_eq!(seen(&harness, "花壇の plan 1"), 1);
    harness.set_size(egui::vec2(600.0, 800.0));
    harness.run();
    assert_eq!(seen(&harness, "花壇の plan 1"), 0);
    assert_eq!(seen(&harness, "/garden/T-7/plan-1.html"), 1);
}

#[test]
fn 開いたページだけを出す間は_続きを聞かない() {
    let mut harness = open("", API, &answer(vec![page("plan", 2)], Some("n1")));
    let asked = |harness: &mut Harness<'_, App>| {
        let of =
            |effect: &Effect| matches!(effect, Effect::Fetch(fetch) if fetch.url.contains("at="));
        effects(harness).iter().filter(|effect| of(effect)).count()
    };
    harness.set_size(egui::vec2(600.0, 800.0));
    harness
        .state_mut()
        .moved("/pages/", "?open=/garden/T-7/plan-2.html");
    harness.run();
    // 前に頼んだ続きが届いても、次の続きは聞かない。
    let more = answer(vec![page("plan", 1)], Some("n2"));
    answer_fetch(harness.state_mut(), "/api/pages?at=n1", json(&more));
    assert_eq!(asked(&mut harness), 0);
}

#[test]
fn callboard_の続きの_url_は_初めから見せる() {
    let rows = answer(vec![page("plan", 1)], None);
    let mut harness = open("?at=n1&kind=plan", "/api/pages?kind=plan", &rows);
    // 候補の列も出る。
    let more = press(&mut harness, "rose-1 3");
    assert_eq!(more.as_deref(), Some("/pages/?kind=plan&session=s-1"));
}

#[test]
fn 上の帯の待ちの数は_押すとその待ちだけを出し_もう_1_度押すと外す() {
    let rows = answer(vec![page("review", 1)], None);
    let mut harness = open("?kind=review", "/api/pages?kind=review", &rows);
    let bar = |harness: &mut Harness<'_, App>| {
        // 列の候補と同じ名なので、上の帯の方（右）を押す。
        let same = harness.query_all_by_label_contains("上げた 1");
        let right = same.max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
        right.unwrap().click();
        harness.run();
        effects(harness)
    };
    let only = "/pages/?reply=waiting&on=tpm".to_owned();
    assert!(bar(&mut harness).contains(&Effect::Push(only)));
    let off = "/pages/".to_owned();
    assert!(bar(&mut harness).contains(&Effect::Push(off)));
}

#[test]
fn 画面だけの引数と_組でない引数は_読む時に落とす() {
    let rows = answer(vec![page("plan", 1)], None);
    // `on` は返事の状態と組の時だけ。知らない値は、付けなかったのと同じ。
    for search in [
        "?open=/garden/T-7/plan-1.html&on=review",
        "?reply=maybe&on=tpm&verdict=good&sort=title&open=x&unknown=1",
    ] {
        open(search, API, &rows);
    }
    // 並べ替えは無くなった（いつも新しい順）。前の URL の `sort` は、付けなかったのと同じで、並べ替えのボタンも無い。
    let harness = open(
        "?on=review&reply=waiting&sort=created_at",
        "/api/pages?reply=waiting&on=review",
        &rows,
    );
    assert_eq!(seen(&harness, "新しい順") + seen(&harness, "古い順"), 0);
}

#[test]
fn 絞り込みは_重ね_もう_1_度押すと外す() {
    let rows = answer(vec![page("review", 1)], None);
    let mut harness = open("?open=/garden/T-7/plan-1.html", API, &rows);
    // 条件を替えても、開いたページは残る。
    let open_page = "open=%2Fgarden%2FT-7%2Fplan-1.html";
    let url = press(&mut harness, "review 4");
    assert_eq!(url, Some(format!("/pages/?kind=review&{open_page}")));
    // 読み直す間も、候補は残る。
    let url = press(&mut harness, "上げた 1");
    let both = format!("/pages/?kind=review&reply=waiting&on=tpm&{open_page}");
    assert_eq!(url, Some(both));
    let url = press(&mut harness, "review 4");
    assert_eq!(
        url,
        Some(format!("/pages/?reply=waiting&on=tpm&{open_page}"))
    );
    // 送り手は名で出し、id で絞る。workspace には、そこで置かれた Key を添える。
    let url = press(&mut harness, "rose-1 3");
    let sender = format!("/pages/?reply=waiting&on=tpm&session=s-1&{open_page}");
    assert_eq!(url, Some(sender));
    assert_eq!(seen(&harness, "w1 ・ T-7, T-8 6"), 1);
    // 絞りを外す（開いたページは残る）。
    let url = press(&mut harness, "絞り込みを外す");
    assert_eq!(url, Some(format!("/pages/?{open_page}")));
}

#[test]
fn 待ちの数を_帯と題に出し_押すと_その待ちの全部を出す() {
    let mut app = App::new(Lang::Ja, "/pages/", "?kind=plan");
    app.take_effects();
    app.moved("/pages/", "?kind=plan");
    let rows = answer(vec![page("plan", 1)], None);
    answer_fetch(&mut app, "/api/pages?kind=plan", json(&rows));
    let titles = app.take_effects();
    let title = Effect::Title("返事待ち 2 件 ・ ページ · lightboard".to_owned());
    assert_eq!(titles, [title]);
    let mut harness = harness(app);
    // 帯と、絞り込みの列。レビュー待ちは 0 件なので、どちらにも出ない。
    assert_eq!(seen(&harness, "返事待ち 2"), 2);
    assert_eq!(seen(&harness, "レビュー待ち 0"), 0);
    harness.state_mut().take_effects();
    let band = harness.get_all_by_label("返事待ち 2").last().unwrap();
    band.click();
    let url = pushed(&mut harness);
    assert_eq!(url.as_deref(), Some("/pages/?reply=waiting"));
}

#[test]
fn 候補の多い組は畳み_開くと_中から探せる() {
    let mut rows = answer(vec![page("plan", 1)], None);
    let keys = (1..=30).map(|n| choice(&format!("T-{n}"), 100 + n, None));
    rows.counts = Some(Section::Ready(Counts {
        keys: keys.collect(),
        ..Counts::default()
    }));
    let mut harness = open("?key=T-20", "/api/pages?key=T-20", &rows);
    // 頭の 5 件と、選んである物だけ。
    assert_eq!(seen(&harness, "T-5 105"), 1);
    assert_eq!(seen(&harness, "T-6 106"), 0);
    assert_eq!(seen(&harness, "T-20 120"), 1);
    harness.get_by_label("ほか 24 件を表示").click();
    harness.run();
    assert_eq!(seen(&harness, "T-6 106"), 1);
    // 列の欄は、帯の「探す」より先に描く。
    let field = |harness: &Harness<'_, App>, act: &dyn Fn(&Node<'_>)| {
        let mut fields = harness.get_all_by_role(Role::TextInput);
        act(&fields.next().unwrap());
    };
    field(&harness, &|field| field.focus());
    harness.run();
    field(&harness, &|field| field.type_text("t-2"));
    harness.run();
    // 大文字と小文字を分けない。
    assert_eq!(seen(&harness, "T-2 102"), 1);
    assert_eq!(seen(&harness, "T-29 129"), 1);
    assert_eq!(seen(&harness, "T-6 106"), 0);
    harness.get_by_label("畳む").click();
    harness.run();
    assert_eq!(seen(&harness, "T-29 129"), 0);
}

#[test]
fn 候補に無い今の絞りも_外せるように出す() {
    let mut row = page("plan", 1);
    row.sender = Some(Sender {
        reference: "x:9".to_owned(),
        session: Some(Session {
            id: "s-9".to_owned(),
            name: "tulip-9".to_owned(),
        }),
    });
    let rows = answer(vec![row], None);
    let search = "?key=T-99&session=s-9";
    let mut harness = open(search, "/api/pages?key=T-99&session=s-9", &rows);
    // 送り手は、読んだ行から名を引く。列の候補と、行。
    assert_eq!(seen(&harness, "tulip-9"), 2);
    let url = press(&mut harness, "T-99");
    assert_eq!(url.as_deref(), Some("/pages/?session=s-9"));
}

#[test]
fn その場で絞り_enter_で全部から探す() {
    let mut other = page("plan", 2);
    other.title = "Pond".to_owned();
    let rows = answer(vec![page("plan", 1), other], None);
    let mut harness = open("?kind=plan", "/api/pages?kind=plan", &rows);
    harness.key_press(Key::Slash);
    harness.run();
    let fields = harness.get_all_by_role(Role::TextInput);
    fields.into_iter().next().unwrap().type_text("pond");
    harness.run();
    assert_eq!(seen(&harness, "Pond"), 1);
    assert_eq!(seen(&harness, "花壇の plan 1"), 0);
    harness.state_mut().take_effects();
    harness.key_press_modifiers(Modifiers::NONE, Key::Enter);
    let url = pushed(&mut harness);
    assert_eq!(url.as_deref(), Some("/pages/?kind=plan&q=pond"));
}

#[test]
fn 続きを読み_印の知らせで_先の行も替わる() {
    let mut harness = open("", API, &answer(vec![page("plan", 2)], Some("n1")));
    let mut more = answer(vec![page("plan", 1)], None);
    more.counts = None;
    answer_fetch(harness.state_mut(), "/api/pages?at=n1", json(&more));
    harness.run();
    assert_eq!(seen(&harness, "花壇の plan 1"), 1);
    // 続きの行（読み直す頭には無い）に、返事と判定が付く。
    hear(
        &mut harness,
        "reply",
        r#"{"path": "/garden/T-7/plan-1.html", "askedAt": "a", "waitsOn": "review"}"#,
    );
    hear(
        &mut harness,
        "review",
        r#"{"path": "/garden/T-7/review-9.html", "verdict": "reject", "targets": ["/garden/T-7/plan-1.html"]}"#,
    );
    harness.run();
    assert_eq!(seen(&harness, "レビュー待ち"), 1);
    assert_eq!(seen(&harness, "review-9"), 1);
    assert_eq!(seen(&harness, "Needs changes"), 1);
}

#[test]
fn 読み直すのは_ページの知らせだけ() {
    let mut harness = open("", API, &answer(vec![page("plan", 1)], None));
    let fetched = |harness: &mut Harness<'_, App>| {
        let of = |effect: &Effect| matches!(effect, Effect::Fetch(fetch) if fetch.url == API);
        effects(harness).iter().filter(|effect| of(effect)).count()
    };
    assert!(harness.state().listening());
    hear(&mut harness, "message-record", "{}");
    assert_eq!(fetched(&mut harness), 0);
    hear(&mut harness, "message", "{}");
    assert_eq!(fetched(&mut harness), 1);
}

#[test]
fn 候補やレビューが読めなくても_一覧は出す() {
    let mut rows = answer(vec![page("plan", 1)], Some("n1"));
    let why = || Text::new("upstream-slow");
    rows.counts = Some(Section::Failed(why()));
    rows.reviews = Section::Failed(why());
    let mut harness = open("", API, &rows);
    assert_eq!(seen(&harness, "花壇の plan 1"), 1);
    let failed = |harness: &Harness<'_, App>| {
        let found = harness.query_all_by_label_contains("レビューの印を読めませんでした");
        found.count()
    };
    assert_eq!(failed(&harness), 1);
    // 続きの分が読めても、頭の行の印は無いまま。
    let more = answer(vec![page("plan", 0)], None);
    answer_fetch(harness.state_mut(), "/api/pages?at=n1", json(&more));
    harness.run();
    assert_eq!(seen(&harness, "花壇の plan 0"), 1);
    assert_eq!(failed(&harness), 1);
}

#[test]
fn 続きの行のレビューが読めなかった訳は_次の続きが読めても残す() {
    let mut harness = open("", API, &answer(vec![page("plan", 3)], Some("n1")));
    let mut failed = answer(vec![page("plan", 2)], Some("n2"));
    failed.reviews = Section::Failed(Text::new("upstream-slow"));
    let last = answer(vec![page("plan", 1)], None);
    for (at, more) in [("n1", failed), ("n2", last)] {
        let url = format!("{API}?at={at}");
        answer_fetch(harness.state_mut(), &url, json(&more));
        harness.run();
    }
    assert_eq!(seen(&harness, "花壇の plan 1"), 1);
    let why = harness.query_all_by_label_contains("レビューの印を読めませんでした");
    assert_eq!(why.count(), 1);
}

#[test]
fn 新着の印は_上に足された行だけを数える() {
    let many = |from: u32, to: u32| (from..=to).map(|n| page("plan", n)).collect::<Vec<_>>();
    let news = |search: &str, rows: Vec<Page>, fresh: Vec<Page>| {
        let url = format!("{API}{search}");
        let mut harness = open(search, &url, &answer(rows, None));
        // 下へ送ってから、読み直す。
        for _ in 0..3 {
            harness.key_press(Key::PageDown);
            harness.run();
        }
        hear(&mut harness, "message", "{}");
        harness.step();
        answer_fetch(harness.state_mut(), &url, json(&answer(fresh, None)));
        harness.run();
        harness.query_all_by_label_contains("● 新着").count()
    };
    let newest = |to| many(1, to).into_iter().rev().collect::<Vec<_>>();
    assert_eq!(news("", newest(60), newest(61)), 1);
}

#[test]
fn 未読は_初めて開いた時より後のまだ開いていないページ_開くと消えて覚える() {
    let at = |n, created_at| Page {
        created_at,
        ..page("plan", n)
    };
    let rows = answer(vec![at(3, NOW + 2), at(2, NOW + 1), at(1, NOW - 1)], None);
    let mut harness = open("", API, &rows);
    // 初めて開いた時を覚える。前から在った物は、未読にしない。
    let since = Effect::Save(
        "callboard.pages.since",
        "2026-11-23T03:34:56.789Z".to_owned(),
    );
    assert!(effects(&mut harness).contains(&since));
    assert_eq!(seen(&harness, "● 未読"), 2);
    // 上から順に、次の未読を開く。
    harness.get_by_label("次の未読を開く（2）").click();
    let done = effects(&mut harness);
    let opened = "/pages/?open=%2Fgarden%2FT-7%2Fplan-3.html".to_owned();
    assert!(done.contains(&Effect::Push(opened)), "{done:?}");
    let saved = Effect::Save(
        "callboard.pages.seen",
        r#"["/garden/T-7/plan-3.html"]"#.to_owned(),
    );
    assert!(done.contains(&saved), "{done:?}");
    assert_eq!(seen(&harness, "● 未読"), 1);
    // ほかのタブで開いた物も、読んだ物になる。
    harness
        .state_mut()
        .restore("callboard.pages.seen", r#"["/garden/T-7/plan-2.html"]"#);
    harness.run();
    assert_eq!(seen(&harness, "● 未読"), 0);
    assert_eq!(harness.query_all_by_label_contains("次の未読").count(), 0);
}

#[test]
fn 次の未読は_その場の絞りで見えている行だけを数える() {
    let at = |n| Page {
        created_at: NOW + 1,
        ..page("plan", n)
    };
    let mut harness = open("", API, &answer(vec![at(3), at(2)], None));
    assert_eq!(seen(&harness, "次の未読を開く（2）"), 1);
    harness.key_press(Key::Slash);
    harness.run();
    let field = harness.get_all_by_role(Role::TextInput).next().unwrap();
    field.type_text("plan 2");
    harness.run();
    assert_eq!(seen(&harness, "次の未読を開く（1）"), 1);
}

#[test]
fn 隠れたタブでも_1_分ごとに読み直し_その間に置かれた数を題に出す() {
    let at = |n, created_at| Page {
        created_at,
        ..page("plan", n)
    };
    let mut harness = open("", API, &answer(vec![at(1, NOW - 1)], None));
    let app = harness.state_mut();
    app.take_effects();
    app.away(true, NOW);
    app.away(true, NOW + 59_000);
    assert_eq!(app.take_effects(), []);
    app.away(true, NOW + 60_000);
    let fresh = answer(vec![at(3, NOW + 2), at(2, NOW + 1), at(1, NOW - 1)], None);
    answer_fetch(app, API, json(&fresh));
    let title = |title: &str| Effect::Title(format!("{title} · lightboard"));
    assert_eq!(app.take_effects(), [title("(2) 返事待ち 2 件 ・ ページ")]);
    // 見に戻ると、数は消える。
    app.away(false, NOW + 61_000);
    assert_eq!(app.take_effects(), [title("返事待ち 2 件 ・ ページ")]);
}

#[test]
fn 置き場の縮めの今を_見立てごとの字で出し_読めない時は出さない() {
    let shrink = |state: ShrinkState| Shrink {
        enabled: state != ShrinkState::Off,
        running: false,
        threshold_bytes: 52_428_800,
        pending_count: 3,
        pending_bytes: 1_048_576,
        shrunk_count: 513,
        saved_bytes: 99_443_650,
        last_shrunk_at: None,
        last_run: None,
        state,
    };
    let shown = |shrink: Option<Section<Shrink>>| {
        let mut rows = answer(vec![page("plan", 1)], None);
        rows.shrink = shrink;
        let mut harness = open("", API, &rows);
        harness.run();
        let lines = [
            "古い画像の縮め: ",
            "古い画像の縮めは止めて",
            "前の回が落ちました",
            "2 日より進んでいません",
        ];
        lines.map(|line| harness.query_all_by_label_contains(line).count())
    };
    assert_eq!(
        shown(Some(Section::Ready(shrink(ShrinkState::Fine)))),
        [1, 0, 0, 0]
    );
    assert_eq!(
        shown(Some(Section::Ready(shrink(ShrinkState::Off)))),
        [0, 1, 0, 0]
    );
    assert_eq!(
        shown(Some(Section::Ready(shrink(ShrinkState::Failed)))),
        [0, 0, 1, 0]
    );
    assert_eq!(
        shown(Some(Section::Ready(shrink(ShrinkState::Behind)))),
        [0, 0, 0, 1]
    );
    // 縮めを持たない前の版の置き場（読めなかった訳）では、何も出さない。
    assert_eq!(
        shown(Some(Section::Failed(Text::new("upstream-slow")))),
        [0, 0, 0, 0]
    );
    assert_eq!(shown(None), [0, 0, 0, 0]);
}
