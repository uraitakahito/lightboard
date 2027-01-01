//! スキン: server の一覧（`GET /api/skins`）から選び、役割の色と形・図の割り当て・看板のモデルの読む先を替える。
mod common;

use egui::Color32;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use lightboard_app::board::rules::{Item, Rules, Slot};
use lightboard_app::network::stage::Role;
use lightboard_app::scene::Form;
use lightboard_app::settings::{SETTINGS, SKIN};
use lightboard_app::skin::{self, Skin};
use lightboard_app::{App, Effect, Failure, Lang};

/// server の答え: 看板のモデルを出さない物・自分のモデルを持つ物・読めない物・図の割り当てを持つ物。
const LIST: &str = r##"{"skins":[
    {"id":"calm","body":{"name":{"ja":"おだやか","en":"Calm"},
        "colors":{"tpm":"#c9c2a0","human":"#101010"},"forms":{"staff-engineer":"cube"}},"sign":"none"},
    {"id":"cat","body":{},"sign":"own"},
    {"id":"gone","sign":"default","unread":"noFile"},
    {"id":"stuck","body":{"name":{"ja":"止まりを見る"},"rules":{"height":"still","color":"model"}},"sign":"default"}
]}"##;

/// 出した頼みの URL と、覚えた値・消した名（出した順）。
#[derive(Debug, Default)]
struct Done {
    fetched: Vec<(u64, String)>,
    saved: Vec<(&'static str, String)>,
    forgot: Vec<&'static str>,
}

impl Done {
    fn id(&self, url: &str) -> Option<u64> {
        let found = self.fetched.iter().find(|(_, fetched)| fetched == url);
        found.map(|(id, _)| *id)
    }
}

fn take(app: &mut App) -> Done {
    let mut done = Done::default();
    for effect in app.take_effects() {
        match effect {
            Effect::Fetch(fetch) => done.fetched.push((fetch.id, fetch.url)),
            Effect::Save(name, value) => done.saved.push((name, value)),
            Effect::Forget(name) => done.forgot.push(name),
            _ => {}
        }
    }
    done
}

/// path を開き、スキンの一覧に `answer` で答える。
fn open(path: &str, skin: Option<&str>, answer: Result<&str, Failure>) -> (App, Done) {
    let mut app = App::new(Lang::Ja, path, "");
    if let Some(skin) = skin {
        app.restore(SKIN, skin);
    }
    let first = take(&mut app);
    let id = first.id("/api/skins").expect("スキンの一覧を頼む");
    app.answered(id, answer.map(|body| body.as_bytes().to_vec()));
    (app, first)
}

fn look(skin: Option<&str>) -> Harness<'static, App> {
    let (app, _) = open("/settings/look", skin, Ok(LIST));
    let mut harness = common::harness(app);
    harness.state_mut().take_effects();
    harness
}

#[test]
fn 見た目の項に_標準と_読めたスキンを並べ_読めないスキンは訳を出す() {
    let harness = look(None);
    harness.get_by_label("スキン");
    // 名は、今の言語の字。無ければ folder の名。
    for name in ["標準", "おだやか", "cat", "止まりを見る"] {
        harness.get_by_label(name);
    }
    assert_eq!(harness.query_all_by_label("gone").count(), 0);
    harness.get_by_label_contains("skin.json が無いか、開けません");
    assert_eq!(harness.state().status()["skin"], "");
    assert_eq!(skin::current(), Skin::STANDARD);
}

#[test]
fn 一覧が空なら_標準だけを出し_置き方を言う() {
    let (app, _) = open("/settings/look", None, Ok(r#"{"skins":[]}"#));
    let harness = common::harness(app);
    harness.get_by_label("標準");
    harness.get_by_label_contains("LIGHTBOARD_SKINS_DIR");
}

#[test]
fn スキンを選ぶと_覚え_色と形が替わり_合わない欄は標準のまま訳を出す() {
    let mut harness = look(None);
    harness.get_by_label("おだやか").click();
    harness.run();
    let done = take(harness.state_mut());
    assert_eq!(done.saved, [(SKIN, "calm".to_owned())]);
    assert_eq!(harness.state().status()["skin"], "calm");
    let now = skin::current();
    assert_eq!(now.color(Role::Tpm), Color32::from_rgb(0xc9, 0xc2, 0xa0));
    assert_eq!(now.form(Role::StaffEngineer), Form::Cube);
    // 図の地に対して暗すぎる色は読まず、欄の名を出す。
    assert_eq!(now.color(Role::Human), Skin::STANDARD.color(Role::Human));
    harness.get_by_label_contains("colors.human");
    // 図の割り当てを持たないスキンは、設定の割り当てを替えない。
    assert_eq!(harness.state().settings().rules, Rules::STANDARD);

    // 標準に戻すと、覚えた名を消し、色と形が戻る。
    harness.get_by_label("標準").click();
    harness.run();
    let done = take(harness.state_mut());
    assert_eq!((done.forgot, done.saved), (vec![SKIN], vec![]));
    assert_eq!(harness.state().status()["skin"], "");
    assert_eq!(skin::current(), Skin::STANDARD);
    assert_eq!(
        harness.query_all_by_label_contains("colors.human").count(),
        0
    );
}

#[test]
fn 図の割り当てを持つスキンを選ぶと_設定の割り当てもその値になり_後の選びは残る() {
    let mut harness = look(None);
    harness.get_by_label("止まりを見る").click();
    harness.run();
    let want = Rules::STANDARD
        .with(Slot::Height, Item::Still)
        .with(Slot::Color, Item::Model);
    assert_eq!(harness.state().settings().rules, want);
    let done = take(harness.state_mut());
    assert_eq!(done.saved[0], (SKIN, "stuck".to_owned()));
    let settings = done.saved.iter().find(|(name, _)| *name == SETTINGS);
    assert!(settings.unwrap().1.contains(r#""height":"still""#));
    // 割り当てを持たないスキンと標準に替えても、割り当ては残る（割り当ては設定の「現況」で替える）。
    for name in ["cat", "標準"] {
        harness.get_by_label(name).click();
        harness.run();
        assert_eq!(harness.state().settings().rules, want);
    }
}

#[test]
fn 覚えたスキンは_開いた時に効き_割り当ては替えず_一覧に無ければ標準() {
    let harness = look(Some("stuck"));
    assert_eq!(harness.state().status()["skin"], "stuck");
    // 開き直した時は、設定の割り当て（後から替えたかもしれない）を、スキンの値で上書きしない。
    assert_eq!(harness.state().settings().rules, Rules::STANDARD);
    for gone in ["nope", "gone", "../cat", "Calm"] {
        let harness = look(Some(gone));
        assert_eq!(harness.state().status()["skin"], "", "{gone}");
        assert_eq!(skin::current(), Skin::STANDARD, "{gone}");
    }
    // 覚えた物の「設定」の行は、スキンを選んでいれば「替えてある」。戻すと、スキンの名も消す。
    let (app, _) = open("/settings/saved", Some("calm"), Ok(LIST));
    let mut harness = common::harness(app);
    harness.state_mut().take_effects();
    harness.get_by_label("初めの値から替えてある");
    // 「戻す」は行ごとに在る（並びの終わりが設定）。替えてある設定の行だけが押せる。
    let resets: Vec<_> = harness.query_all_by_label("戻す").collect();
    let enabled = resets
        .iter()
        .map(|node| !node.accesskit_node().is_disabled());
    assert_eq!(
        enabled.collect::<Vec<_>>(),
        [false, false, false, false, true]
    );
    resets[4].click();
    harness.run();
    assert!(take(harness.state_mut()).forgot.contains(&SKIN));
    assert_eq!(harness.state().status()["skin"], "");
}

#[test]
fn 看板のモデルは_スキンが決めた先から読む() {
    // スキンを覚えていなければ、すぐ server の設定のモデルを読む。
    let (mut app, first) = open("/board", None, Ok(LIST));
    assert!(first.id("/api/sign-model").is_some());
    assert!(take(&mut app).fetched.is_empty());

    // 自分のモデルを持つスキン: 一覧が届くまで待ち、届いたらスキンのモデルを読む（server の設定のモデルは読まない）。
    let (mut app, first) = open("/board", Some("cat"), Ok(LIST));
    assert_eq!(first.id("/api/sign-model"), None);
    let after = take(&mut app);
    assert!(after.id("/api/skins/cat/sign").is_some(), "{after:?}");
    assert_eq!(after.id("/api/sign-model"), None);

    // 看板のモデルを出さないスキン: 何も読まない。
    let (mut app, first) = open("/board", Some("calm"), Ok(LIST));
    assert_eq!(first.id("/api/sign-model"), None);
    assert!(take(&mut app).fetched.is_empty());
    assert_eq!(app.status()["model"], "none");

    // 看板を書かないスキン・一覧に無いスキン・一覧を読めない時: server の設定のモデル。
    for (skin, answer) in [
        ("stuck", Ok(LIST)),
        ("nope", Ok(LIST)),
        ("cat", Err(Failure::Unreachable)),
    ] {
        let (mut app, first) = open("/board", Some(skin), answer);
        assert_eq!(first.id("/api/sign-model"), None, "{skin}");
        assert!(take(&mut app).id("/api/sign-model").is_some(), "{skin}");
    }
}

#[test]
fn ほかの_tab_で選んだスキンは_この_tab_にも届き_モデルを読み直す() {
    let (mut app, _) = open("/board", None, Ok(LIST));
    app.restore(SKIN, "cat");
    assert_eq!(app.status()["skin"], "cat");
    assert!(take(&mut app).id("/api/skins/cat/sign").is_some());
    app.forget(SKIN);
    assert_eq!(app.status()["skin"], "");
    assert!(take(&mut app).id("/api/sign-model").is_some());
}
