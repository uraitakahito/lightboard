//! 課題の一覧の画面。data は作り物。
mod common;

use common::{NOW, answer_fetch, harness};
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use lightboard_app::{App, Effect, Failure, Lang, Notice};
use lightboard_core::exchanges::{Holder, Span};
use lightboard_core::tasks::{DAY_MS, Status, Task, Tasks, Waiting};

const API: &str = "/api/tasks?days=7";
const HOUR: i64 = 60 * 60 * 1000;
const FIND: &str = "Key・見出し・本文の頭から探す（/）";

fn task(project: &str, key: &str, status: Status) -> Task {
    Task {
        project: project.to_owned(),
        key: key.to_owned(),
        count: 4,
        first: NOW - 30 * HOUR,
        last: NOW - HOUR,
        heading: "notify".to_owned(),
        head: format!("{key} の話"),
        status,
        ball: vec![Span {
            from: NOW - 30 * HOUR,
            to: None,
            holder: Holder::Member,
        }],
        turns: Vec::new(),
    }
}

fn waiting(holder: Holder, hours: i64) -> Status {
    Status::Waiting(Waiting {
        holder,
        since: NOW - hours * HOUR,
        count: 2,
    })
}

fn tasks() -> Tasks {
    Tasks {
        from: NOW - 7 * DAY_MS,
        partial: false,
        read: 40,
        tasks: vec![
            task("-home-ann-rose", "R-1", Status::Done),
            task("-home-ann-rose", "R-2", waiting(Holder::Member, 1)),
            task("-home-ann-bed", "B-1", waiting(Holder::Pm, 2)),
            task("-home-ann-rose", "R-3", waiting(Holder::Pm, 27)),
            task("garden", "G-1", Status::Idle),
        ],
    }
}

fn json(tasks: &Tasks) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(tasks).unwrap())
}

fn open(search: &str, tasks: &Tasks) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/messages/tasks", search);
    answer_fetch(&mut app, API, json(tasks));
    harness(app)
}

/// 出ている課題の Key（上から順）。
fn keys(harness: &Harness<'_, App>) -> Vec<String> {
    let links = harness.query_all_by_role(Role::Link);
    let mut keys: Vec<(f32, String)> = links
        .filter_map(|link| {
            let name = link.accesskit_node().label()?;
            let key = name
                .split_once('-')
                .is_some_and(|(head, _)| head.len() == 1);
            key.then(|| (link.rect().top(), name))
        })
        .collect();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    keys.into_iter().map(|(_, key)| key).collect()
}

/// 移った先の URL。
fn pushed(harness: &mut Harness<'_, App>) -> Vec<String> {
    let effects = harness.state_mut().take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Push(url) => Some(url),
            _ => None,
        })
        .collect()
}

fn fetches(harness: &mut Harness<'_, App>) -> Vec<String> {
    let effects = harness.state_mut().take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Fetch(fetch) => Some(fetch.url),
            _ => None,
        })
        .collect()
}

#[test]
fn 誰の返事を待っているかでまとめ_待ちの長い物から並べる() {
    let harness = open("", &tasks());
    assert_eq!(keys(&harness), ["R-3", "B-1", "R-2", "G-1", "R-1"]);
    harness.get_by_label("HUMANの返事待ち");
    harness.get_by_label("1 日 3 時間");
    harness.get_by_label("2 時間 0 分");
    // project の名は、共通の頭を省く。
    assert!(harness.query_all_by_label("rose").count() >= 3);
    // 件数は、左の列に出す。
    for choice in ["返事待ちの全部 3", "HUMANの返事待ち 2", "TPMの返事待ち 0"] {
        harness.get_by_label(choice);
    }
}

#[test]
fn 絞りは_url_に書き_もう一方の件数を絞りの内の数にする() {
    let mut harness = open("", &tasks());
    pushed(&mut harness);
    harness.get_by_label("HUMANの返事待ち 2").click();
    harness.run();
    assert_eq!(pushed(&mut harness), ["/messages/tasks?status=pm"]);
    assert_eq!(keys(&harness), ["R-3", "B-1"]);
    harness.get_by_label("rose 1").click();
    harness.run();
    let url = "/messages/tasks?project=-home-ann-rose&status=pm";
    assert_eq!(pushed(&mut harness), [url]);
    assert_eq!(keys(&harness), ["R-3"]);
    // もう 1 度押すと外す。
    harness.get_by_label("HUMANの返事待ち 1").click();
    harness.run();
    assert_eq!(keys(&harness), ["R-3", "R-2", "R-1"]);

    // callboard の URL も、そのまま使える。
    let harness = open("?waiting=1&at=x", &tasks());
    assert_eq!(keys(&harness), ["R-3", "B-1", "R-2"]);
}

#[test]
fn url_の_status_は_human_も_ceo_も_pm_と同じ絞りに読み_書くのは_pm() {
    for status in ["human", "ceo"] {
        let mut harness = open(&format!("?status={status}"), &tasks());
        assert_eq!(keys(&harness), ["R-3", "B-1"], "{status}");
        pushed(&mut harness);
        harness.get_by_label("rose 1").click();
        harness.run();
        let url = "/messages/tasks?project=-home-ann-rose&status=pm";
        assert_eq!(pushed(&mut harness), [url], "{status}");
    }
}

#[test]
fn human_と_ceo_への問いの見出しは_pm_への問いと同じ字で出す() {
    let mut list = tasks();
    list.tasks[1].heading = "ask-human".to_owned();
    list.tasks[2].heading = "ask-ceo".to_owned();
    list.tasks[3].heading = "ask-pm".to_owned();
    let harness = open("", &list);
    assert_eq!(harness.query_all_by_label("HUMAN に確認").count(), 3);
}

#[test]
fn 期間を替えると_読み直す() {
    let mut harness = open("", &tasks());
    harness.state_mut().take_effects();
    harness.get_by_label("14 日").click();
    harness.run();
    assert_eq!(fetches(&mut harness), ["/api/tasks?days=14"]);
}

#[test]
fn 探して_1_つに決まれば_enter_で開く() {
    let mut harness = open("", &tasks());
    pushed(&mut harness);
    let mut enter = |text: &str| {
        harness.state_mut().moved("/messages/tasks", "");
        harness.run();
        pushed(&mut harness);
        let find = harness.get_by_role_and_label(Role::TextInput, FIND);
        find.focus();
        harness.run();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        harness.event(Event::Text(text.to_owned()));
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
        pushed(&mut harness)
    };
    assert_eq!(enter("R-"), [""; 0], "3 つ当たる");
    assert_eq!(enter("G-1 の"), ["/messages/tasks/G-1?project=garden"]);
    // 期間より古い課題は、Key をそのまま打てば開ける。
    assert_eq!(enter("OLD-9"), ["/messages/tasks/OLD-9"]);
    // 画面に出していない、project の名の頭には当てない。
    assert_eq!(enter("home"), [""; 0]);
    harness.get_by_label("合う課題はありません");
}

#[test]
fn project_の名は_左の列と行で同じ物を書く() {
    let mut data = tasks();
    data.tasks = vec![
        task("-home-ann-rose", "R-1", Status::Idle),
        task("garden", "G-1", Status::Idle),
        task("-home-ann-rose", "R-2", Status::Idle),
    ];
    let harness = open("", &data);
    harness.get_by_label("-home-ann-rose 2");
    assert_eq!(harness.query_all_by_label("-home-ann-rose").count(), 2);
}

#[test]
fn 行のどこを押しても_やりとりを開く() {
    let mut harness = open("", &tasks());
    pushed(&mut harness);
    harness.get_by_label("G-1 の話").click();
    harness.run();
    let open = ["/messages/tasks/G-1?project=garden"];
    assert_eq!(pushed(&mut harness), open);
}

/// 釦が選ばれているか。
fn chosen(harness: &Harness<'_, App>, name: &str) -> bool {
    let node = harness.get_by_label(name).accesskit_node();
    node.toggled() == Some(Toggled::True) || node.is_selected() == Some(true)
}

fn wheel(harness: &mut Harness<'_, App>, delta: Vec2) {
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: MouseWheelSource::Unknown,
        delta,
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn 縦に送る間の_横のぶれでは_時間の軸を動かさない() {
    let mut harness = open("", &tasks());
    harness.hover_at(pos2(1000.0, 400.0));
    harness.run();
    wheel(&mut harness, vec2(3.0, -40.0));
    assert!(chosen(&harness, "24 時間"));
    wheel(&mut harness, vec2(40.0, -3.0));
    assert!(!chosen(&harness, "24 時間"));
}

#[test]
fn 時間の軸は_広げてずらせて_全体に戻せる() {
    let mut harness = open("", &tasks());
    assert!(chosen(&harness, "24 時間"));
    let on = pos2(1000.0, 400.0);
    harness.hover_at(on);
    harness.run();
    harness.event(Event::Zoom(3.0));
    harness.run();
    assert!(!chosen(&harness, "24 時間") && !chosen(&harness, "全体"));
    harness.drag_at(on);
    harness.run();
    harness.hover_at(on + vec2(90.0, 0.0));
    harness.run();
    harness.drop_at(on + vec2(90.0, 0.0));
    harness.run();
    // つかんで動かしても、課題は開かない。
    assert_eq!(pushed(&mut harness), [""; 0]);
    harness.get_by_label("全体").click();
    harness.run();
    assert!(chosen(&harness, "全体"));
}

#[test]
fn 新着で読み直し_読み切れない時と空の時は_訳を出す() {
    let mut data = tasks();
    data.partial = true;
    let mut harness = open("", &data);
    harness.get_by_label_contains("より後だけを読みました");
    assert!(harness.state().listening());
    harness.state_mut().take_effects();
    let notice = Notice::Event("message-record".to_owned(), String::new());
    harness.state_mut().noticed(notice);
    harness.step();
    assert_eq!(fetches(&mut harness), [API]);

    let harness = open("?project=other", &tasks());
    harness.get_by_label("合う課題はありません");
}

/// 覚えるように頼んだ、外した project。
fn saved(harness: &mut Harness<'_, App>) -> Vec<String> {
    let effects = harness.state_mut().take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Save("lightboard-hidden-projects", names) => Some(names),
            _ => None,
        })
        .collect()
}

#[test]
fn project_を一覧から外して覚え_名指せば出し_戻せる() {
    let mut harness = open("", &tasks());
    assert_eq!(saved(&mut harness), [""; 0]);
    let toggle = |harness: &mut Harness<'_, App>| {
        let name = "-home-ann-rose を一覧に出す";
        harness.get_by_role_and_label(Role::CheckBox, name).click();
        harness.run();
    };
    toggle(&mut harness);
    assert_eq!(saved(&mut harness), [r#"["-home-ann-rose"]"#]);
    assert_eq!(keys(&harness), ["B-1", "G-1"]);
    // 様子の件数にも数えない。外した project の行は、件数ごと残る。
    harness.get_by_label("返事待ちの全部 1");
    harness.get_by_label("rose 3");
    harness.get_by_label("外した project の課題 3 件");
    // 名指した時は、外していても出す。
    harness.get_by_label("rose 3").click();
    harness.run();
    assert_eq!(keys(&harness), ["R-3", "R-2", "R-1"]);
    assert_eq!(
        harness
            .query_all_by_label_contains("外した project")
            .count(),
        0
    );
    harness.get_by_label("HUMANの返事待ち 1");
    harness.get_by_label("rose 3").click();
    harness.run();
    assert_eq!(keys(&harness), ["B-1", "G-1"]);
    toggle(&mut harness);
    assert_eq!(saved(&mut harness), ["[]"]);
    assert_eq!(keys(&harness).len(), 5);
}

#[test]
fn 外した_project_を覚えていて_みな外れていれば訳を出す() {
    let start = |names: &str| {
        let mut app = App::new(Lang::Ja, "/messages/tasks", "");
        app.restore("lightboard-hidden-projects", names);
        answer_fetch(&mut app, API, json(&tasks()));
        harness(app)
    };
    assert_eq!(keys(&start(r#"["garden","gone"]"#)).len(), 4);
    // 読めない値は、無いのと同じ。
    assert_eq!(keys(&start("garden")).len(), 5);
    let all = start(r#"["garden","-home-ann-rose","-home-ann-bed"]"#);
    assert_eq!(keys(&all), [""; 0]);
    all.get_by_label("合う課題はありません");
}
