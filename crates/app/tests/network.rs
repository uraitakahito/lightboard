//! 相関図の画面: 置き方・指の当たる所・絞り・URL・選んだ物のパネル。
mod common;

use common::{NOW, answer_fetch};
use egui::accesskit::{Role as Kind, Toggled};
use egui::{Key, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use lightboard_app::network::stage::{self, Label, Look, Pick, Role, What};
use lightboard_app::scene::{Camera, View};
use lightboard_app::{App, Effect, Lang, Notice};
use lightboard_core::graph::ci::{self, Attempt, Ci, State};
use lightboard_core::graph::lanes::{Edge, Lane, Session, Span, Spend};
use lightboard_core::graph::panel::{
    Event, Family, Member, Messages, Relative, SessionPanel, Setting, TaskLane, TaskPanel, Usage,
};
use lightboard_core::graph::{Cost, Graph};
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use lightboard_core::usage::summary::{Peak, Total};

const HOUR: i64 = 3_600_000;
const FROM: i64 = NOW - 24 * HOUR;
/// 図の期間の始めを、URL に書く字（日本の時刻の分）。
const SINCE: &str = "2026-11-22T12:34";
const RECT: Rect = Rect {
    min: Pos2::ZERO,
    max: pos2(1000.0, 700.0),
};

/// 期間の始めから `hours` 時間の時刻。
const fn at(hours: i64) -> i64 {
    FROM + hours * HOUR
}

/// セッション。居た間は、`start` から `end`（無ければ、今も居る）。
fn session(
    name: &str,
    role: Option<&str>,
    lane: Option<&str>,
    start: i64,
    end: Option<i64>,
) -> Session {
    let live = end.is_none();
    let span = Span {
        start,
        end: end.unwrap_or(NOW),
        open: live,
        inferred: false,
    };
    Session {
        id: format!("id-{name}"),
        name: name.to_owned(),
        kind: if role.is_some() { "ai" } else { "human" }.to_owned(),
        role: role.map(str::to_owned),
        director: false,
        lane: lane.map(str::to_owned),
        model: role.map(|_| "claude-opus-5-6".to_owned()),
        effort: role.map(|_| "high".to_owned()),
        present: live,
        inferred: false,
        live,
        start,
        end: span.end,
        spans: lane.map(|_| span).into_iter().collect(),
        cost: 0,
        spend: Vec::new(),
    }
}

fn edge(kind: &str, from: &str, to: &str) -> Edge {
    Edge {
        id: format!("{from}-{to}"),
        kind: kind.to_owned(),
        from: format!("id-{from}"),
        to: format!("id-{to}"),
    }
}

fn attempt() -> Attempt {
    Attempt {
        repo: "garden".to_owned(),
        run: 1,
        attempt: 2,
        workflow: ".github/workflows/ci.yml".to_owned(),
        event: "pull_request".to_owned(),
        branch: Some("app-12/beds".to_owned()),
        title: Some("花壇を足す".to_owned()),
        key: Some("app-12".to_owned()),
        lane: Some("APP-12".to_owned()),
        status: "completed".to_owned(),
        conclusion: Some("failure".to_owned()),
        hit_time_limit: false,
        url: "https://github.com/example/garden/actions/runs/1".to_owned(),
        start: at(10),
        end: Some(at(12)),
        live: false,
        failed_at: Some(at(12)),
        running: vec![ci::Span {
            start: at(10),
            end: at(12),
        }],
        waiting: Vec::new(),
    }
}

/// 2 課題・5 セッション・4 線と、落ちた CI 1 つ。
fn graph() -> Graph {
    let mut swe = session(
        "app-12-swe.1",
        Some("software-engineer"),
        Some("APP-12"),
        at(6),
        None,
    );
    swe.spend = vec![Spend {
        at: at(14),
        cost: 5_000_000,
    }];
    swe.cost = 5_000_000;
    let lane = |key: &str, start, end, live, cost, sessions: &[&str]| Lane {
        key: key.to_owned(),
        start,
        end,
        live,
        cost,
        sessions: sessions.iter().map(|name| format!("id-{name}")).collect(),
    };
    Graph {
        as_of: NOW,
        now: NOW,
        window: Window {
            from: FROM,
            to: NOW,
        },
        step: 6 * HOUR,
        ticks: vec![at(6), at(12), at(18)],
        lanes: vec![
            lane(
                "APP-12",
                at(6),
                NOW,
                true,
                5_000_000,
                &["app-12-swe.1", "app-12-staff.1"],
            ),
            lane("t-a1b2", at(2), at(5), false, 0, &["t-a1b2-swe.1"]),
        ],
        sessions: vec![
            session("app-tpm.1", Some("tpm"), None, at(1), None),
            session(
                "t-a1b2-swe.1",
                Some("software-engineer"),
                Some("t-a1b2"),
                at(2),
                Some(at(5)),
            ),
            swe,
            session(
                "app-12-staff.1",
                Some("staff-engineer"),
                Some("APP-12"),
                at(9),
                Some(at(11)),
            ),
            session("person.1", None, None, at(0), None),
        ],
        edges: vec![
            edge("launched", "person.1", "app-tpm.1"),
            edge("launched", "app-tpm.1", "app-12-swe.1"),
            edge("launched", "app-12-swe.1", "app-12-staff.1"),
            edge("continued", "t-a1b2-swe.1", "app-tpm.1"),
        ],
        unplaced: 0,
        truncated: false,
        cost: Section::Ready(Cost {
            window: Window {
                from: FROM,
                to: NOW,
            },
            total: 5_000_000,
        }),
        ci: Some(Section::Ready(Ci {
            state: State::Running,
            state_since: None,
            resumes: None,
            until: Some(NOW),
            since: None,
            repos: vec![ci::Repo {
                name: "garden".to_owned(),
                until: Some(NOW),
                since: None,
                failures: 0,
            }],
            attempts: vec![attempt()],
            truncated: false,
        })),
    }
}

fn counts(look: &Look) -> (usize, usize, usize) {
    let shown = stage::build(&graph(), look, None).shown;
    (shown.lanes, shown.sessions, shown.edges)
}

fn whole() -> View {
    stage::whole(RECT.aspect_ratio()).view(RECT)
}

/// `pick` に寄った目。
fn close(pick: &Pick) -> Option<Camera> {
    let now = stage::whole(RECT.aspect_ratio());
    stage::close(&graph(), pick, &now, RECT.aspect_ratio())
}

#[test]
fn 奥行きは_期間の終わりで_0_始めで_いちばん奥で_時刻に戻せる() {
    let window = graph().window;
    assert_eq!(stage::depth(window, NOW), 0.0);
    assert_eq!(stage::depth(window, FROM), -stage::DEPTH);
    // 期間の外は、端で止める。
    assert_eq!(stage::depth(window, NOW + HOUR), 0.0);
    let back = stage::moment(window, stage::depth(window, at(6)));
    assert!((back - at(6)).abs() < 60_000, "{back}");
}

#[test]
fn 全部を見る目では_どの輪も枠に入り_左が過去で右が今() {
    for rect in [RECT, Rect::from_min_size(Pos2::ZERO, vec2(420.0, 700.0))] {
        let view = stage::whole(rect.aspect_ratio()).view(rect);
        let r = stage::RING;
        for z in [0.0, -stage::DEPTH] {
            for at in [[r, 0.0, z], [-r, 0.0, z], [0.0, r, z], [0.0, -r, z]] {
                assert!(rect.contains(view.place(at).unwrap()), "{rect} {at:?}");
            }
        }
        let x = |z| view.place([0.0, 0.0, z]).unwrap().x;
        assert!(x(-stage::DEPTH) < x(0.0));
    }
}

#[test]
fn 寄る目は_どの筋でも_左が過去で_筋の両端が枠に入る() {
    for key in ["APP-12", "t-a1b2"] {
        let pick = Pick::Task(key.to_owned());
        let camera = close(&pick).unwrap();
        let view = camera.view(RECT);
        let graph = graph();
        let lane = graph.lanes.iter().find(|lane| lane.key == key).unwrap();
        let [x, y, _] = camera.target;
        let [from, to] = [lane.start, lane.end]
            .map(|at| view.place([x, y, stage::depth(graph.window, at)]).unwrap());
        assert!(
            RECT.contains(from) && RECT.contains(to),
            "{key}: {from} {to}"
        );
        assert!(from.x < to.x, "{key}: {from} {to}");
    }
    assert!(close(&Pick::Session("id-app-tpm.1".to_owned())).is_some());
    assert!(close(&Pick::Task("APP-99".to_owned())).is_none());
    assert!(close(&Pick::Session("id-none".to_owned())).is_none());
}

#[test]
fn 絞りは_隠したセッションの筋と線も隠す() {
    assert_eq!(counts(&Look::default()), (2, 5, 4));
    let hide = |role| Look {
        hidden: [role].into(),
        ..Look::default()
    };
    assert_eq!(counts(&hide(Role::SoftwareEngineer)), (1, 3, 1));
    assert_eq!(counts(&hide(Role::Human)), (2, 4, 3));
    let find = |text: &str| Look {
        find: text.to_owned(),
        ..Look::default()
    };
    // 課題の Key でも、セッションの名でも。大文字と小文字は分けない。
    assert_eq!(counts(&find(" app-12 ")), (1, 2, 1));
    assert_eq!(counts(&find("TPM")), (0, 1, 0));
    let model = |name: &str| Look {
        model: Some(name.to_owned()),
        ..Look::default()
    };
    assert_eq!(counts(&model("claude-opus-5-6")).1, 4);
    // 空の字は、記録の無い物（人）。
    assert_eq!(counts(&model("")).1, 1);
}

#[test]
fn 指の下の物は_立体_管_ci_の順に当たり_管は_その所の額を持つ() {
    let graph = graph();
    let view = close(&Pick::Task("APP-12".to_owned())).unwrap().view(RECT);
    let stage = stage::build(&graph, &Look::default(), None);
    let spot = |what: What| {
        let ends: Vec<_> = stage.outline(what).collect();
        assert!(!ends.is_empty(), "{what:?} が無い");
        ends
    };
    let [(at, _)] = spot(What::Session(2))[..] else {
        panic!("立体は 1 つ");
    };
    assert_eq!(
        stage.hit(&view, view.place(at).unwrap()),
        Some(What::Session(2))
    );
    let middle = |(from, to): ([f32; 3], [f32; 3])| {
        view.place(std::array::from_fn(|i| (from[i] + to[i]) / 2.0))
            .unwrap()
    };
    // 額の在る 1 時間だけ、額を持つ。前と後は、額の無い管。
    let span = |cost| What::Span {
        session: 2,
        span: 0,
        cost,
    };
    assert_eq!(spot(span(0)).len(), 2);
    let paid = span(5_000_000);
    assert_eq!(stage.hit(&view, middle(spot(paid)[0])), Some(paid));
    let ci = What::Attempt(0);
    assert_eq!(stage.hit(&view, middle(spot(ci)[0])), Some(ci));
    assert_eq!(stage.hit(&view, pos2(-500.0, -500.0)), None);
    // 出さない物には、当たらない。
    let look = Look {
        ci: false,
        ..Look::default()
    };
    let hidden = stage::build(&graph, &look, None);
    assert_eq!(hidden.hit(&view, middle(spot(ci)[0])), None);
}

#[test]
fn 選ぶと_その物の字を先に置く() {
    let names = |pick: Option<Pick>| -> Vec<String> {
        let stage = stage::build(&graph(), &Look::default(), pick.as_ref());
        let names = stage.tags.into_iter().filter_map(|tag| match tag.text {
            Label::Name(name) => Some(name),
            _ => None,
        });
        names.collect()
    };
    // 止まったセッションは、選んだ時だけ名を出す。
    assert!(!names(None).contains(&"app-12-staff.1".to_owned()));
    let staff = Pick::Session("id-app-12-staff.1".to_owned());
    assert_eq!(names(Some(staff))[0], "app-12-staff.1");
    assert_eq!(names(Some(Pick::Task("t-a1b2".to_owned())))[0], "t-a1b2");
}

#[test]
fn 時間の帯は_見えている稼働中のセッションを数える() {
    let bin = |hours: i64| (hours * stage::BUSY as i64 / 24) as usize;
    let busy = stage::build(&graph(), &Look::default(), None).busy;
    assert_eq!(busy.len(), stage::BUSY);
    assert_eq!(
        [busy[bin(1)], busy[bin(3)], busy[bin(10)], busy[bin(20)]],
        [0, 1, 2, 1]
    );
    let look = Look {
        hidden: [Role::StaffEngineer].into(),
        ..Look::default()
    };
    let busy = stage::build(&graph(), &look, None).busy;
    assert_eq!(busy[bin(10)], 1);
}

#[test]
fn 全部を見る目の下に_どの字の置き場も在る() {
    let stage = stage::build(&graph(), &Look::default(), None);
    let view = whole();
    assert!(stage.tags.iter().all(|tag| view.place(tag.at).is_some()));
}

const LANES: &str = "/api/network/lanes";

fn json<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, lightboard_app::Failure> {
    Ok(serde_json::to_vec(value).unwrap())
}

/// 相関図を `search` で開き、`url` の読みに `graph` を渡した画面（動きは止める）。
fn opened(search: &str, url: &str, graph: &Graph) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/graph/network", search);
    app.calm(true);
    answer_fetch(&mut app, url, json(graph));
    common::harness(app)
}

fn has(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.query_all_by_label_contains(label).count() > 0
}

/// 済んでいない頼みのうち、読む URL（外の画面の URL の読みのほか）と、移る URL。
fn asked(harness: &mut Harness<'_, App>) -> (Vec<(u64, String)>, Vec<String>) {
    let (mut read, mut moved) = (Vec::new(), Vec::new());
    for effect in harness.state_mut().take_effects() {
        match effect {
            Effect::Fetch(fetch) if fetch.url != "/api/links" => read.push((fetch.id, fetch.url)),
            Effect::Push(url) => moved.push(url),
            _ => {}
        }
    }
    (read, moved)
}

fn task_panel() -> TaskPanel {
    TaskPanel {
        as_of: NOW,
        window: graph().window,
        key: "APP-12".to_owned(),
        lane: Some(TaskLane {
            start: at(6),
            end: NOW,
            live: true,
            sessions: vec![Member {
                id: "id-app-12-swe.1".to_owned(),
                name: "app-12-swe.1".to_owned(),
                role: Some("software-engineer".to_owned()),
                present: true,
                inferred: false,
            }],
        }),
        truncated: false,
        messages: Section::Ready(Some(Messages {
            count: 12,
            exchanges: 5,
            waiting: 1,
            last: at(20),
            partial: false,
            project: "garden".to_owned(),
        })),
    }
}

#[test]
fn 図の上に_数と額と_ci_の記録の終わりを出す() {
    let harness = opened("", LANES, &graph());
    assert!(has(&harness, "2 課題・5 セッション・4 線"));
    assert!(has(&harness, "額 $5.00"));
    assert!(has(&harness, "CI の記録: 11-23 12:34 まで"));
    assert!(!has(&harness, "見えているのは"));
    assert_eq!(harness.state().status()["network"], "ready");
}

#[test]
fn 額や_ci_を読めない時は_訳を出し_図は出す() {
    let mut graph = graph();
    graph.cost = Section::Failed(Text::new("network-cost-rows"));
    graph.ci = Some(Section::Failed(Text::new("upstream-slow")));
    (graph.unplaced, graph.truncated) = (3, true);
    let harness = opened("", LANES, &graph);
    assert!(has(&harness, "額を読めません（使用量の行が多すぎて"));
    assert!(has(
        &harness,
        "CI の記録を読めません（時間内に答えがありません）"
    ));
    assert!(has(&harness, "3 件あり、図に出していません"));
    assert!(has(&harness, "セッションを読み切れていません"));
    graph.ci = None;
    assert!(has(
        &opened("", LANES, &graph),
        "CI の記録: 設定がありません"
    ));
}

#[test]
fn 動いたセッションが無ければ_そう書く() {
    let mut graph = graph();
    graph.sessions.clear();
    graph.lanes.clear();
    graph.edges.clear();
    let harness = opened("", LANES, &graph);
    assert!(has(&harness, "この期間に動いたセッションはありません"));
}

#[test]
fn 役割の行を押すと隠し_もう一度押すと戻す() {
    let mut harness = opened("", LANES, &graph());
    let row = |harness: &mut Harness<'_, App>| {
        harness
            .get_by_role_and_label(Kind::CheckBox, "Software Engineer")
            .click();
        harness.run();
    };
    row(&mut harness);
    assert!(has(&harness, "見えているのは 1 課題・3 セッション・1 線"));
    row(&mut harness);
    assert!(!has(&harness, "見えているのは"));
    // 居ない役割の行は出さない。
    assert!(!has(&harness, "Auditor"));
}

#[test]
fn director_の印の付いた_tpm_は_見本に_director_の行を出し_tpm_と分けて隠せる() {
    let mut graph = graph();
    let mut boss = session("hq-tpm.1", Some("tpm"), None, at(2), None);
    boss.director = true;
    graph.sessions.push(boss);
    let mut harness = opened("", LANES, &graph);
    harness.get_by_role_and_label(Kind::CheckBox, "Director");
    // 印の無い TPM は、今までどおり TPM の行。
    let tpm = harness
        .query_all_by_role_and_label(Kind::CheckBox, "TPM")
        .count();
    assert_eq!(tpm, 1);
    harness
        .get_by_role_and_label(Kind::CheckBox, "Director")
        .click();
    harness.run();
    let off = harness.get_by_role_and_label(Kind::CheckBox, "Director");
    assert_eq!(off.accesskit_node().toggled(), Some(Toggled::False));
}

#[test]
fn 字を打つと_課題と名で絞り_みな出すで戻す() {
    let mut harness = opened("", LANES, &graph());
    harness.key_press(Key::Slash);
    harness.run();
    harness
        .get_by_label("課題・名で絞る（/）")
        .type_text("app-12");
    harness.run();
    assert!(has(&harness, "見えているのは 1 課題・2 セッション・1 線"));
    harness.get_by_label("みな出す").click();
    harness.run();
    assert!(!has(&harness, "見えているのは"));
}

#[test]
fn 図の課題を押すと_図は読み直さず_パネルだけを読む() {
    let mut harness = opened("", LANES, &graph());
    asked(&mut harness);
    harness.get_by_role_and_label(Kind::Link, "APP-12").click();
    harness.run();
    let (read, moved) = asked(&mut harness);
    // 始めは書き、終わりは書かない（今に付いていく）。
    assert_eq!(moved, [format!("/graph/network?from={SINCE}&task=APP-12")]);
    let [(id, url)] = &read[..] else {
        panic!("{read:?}");
    };
    assert_eq!(*url, format!("/api/network/tasks/APP-12?from={SINCE}"));
    assert_eq!(harness.state().status()["panel"], "loading");

    harness.state_mut().answered(*id, json(&task_panel()));
    harness.run();
    assert_eq!(harness.state().status()["panel"], "ready");
    for text in [
        "期間の額",
        "$5.00",
        "garden",
        "往復",
        "返事待ち",
        "セッション（1）",
    ] {
        assert!(has(&harness, text), "{text}");
    }
    harness.get_by_label("課題のやりとり").click();
    harness.run();
    let (_, moved) = asked(&mut harness);
    assert_eq!(moved, ["/messages/tasks/APP-12?project=garden"]);
}

#[test]
fn 選んだ物は_esc_か閉じるで外れ_図は読み直さない() {
    let search = format!("?from={SINCE}&task=APP-12");
    let url = format!("{LANES}?from={SINCE}");
    for esc in [true, false] {
        let mut harness = opened(&search, &url, &graph());
        asked(&mut harness);
        if esc {
            harness.key_press(Key::Escape);
        } else {
            harness.get_by_label("閉じる").click();
        }
        harness.run();
        let (read, moved) = asked(&mut harness);
        assert_eq!(moved, [format!("/graph/network?from={SINCE}")]);
        assert_eq!(read, []);
        assert_eq!(harness.state().status()["panel"], "");
    }
}

#[test]
fn セッションだけの_url_では_期間を_server_に任せる() {
    let id = "id-app-12-swe.1";
    let url = format!("{LANES}?session={id}");
    let mut harness = opened(&format!("?session={id}"), &url, &graph());
    assert!(has(&harness, "app-12-swe.1"));
    // 期間が在れば、図の読みに、選んだ物は付けない。
    harness.state_mut().moved(
        "/graph/network",
        &format!("?to=2026-11-23T00:00&session={id}"),
    );
    let (read, _) = asked(&mut harness);
    let read: Vec<&str> = read.iter().map(|(_, url)| url.as_str()).collect();
    let lanes = format!("{LANES}?to=2026-11-23T00:00");
    assert_eq!(read, [&*lanes, "/api/network/sessions/id-app-12-swe.1"]);
}

#[test]
fn 期間が替われば_図を読み直す() {
    let mut harness = opened("", LANES, &graph());
    asked(&mut harness);
    harness
        .state_mut()
        .moved("/graph/network", "?label=tpm.key:APP-12");
    let (read, _) = asked(&mut harness);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].1, format!("{LANES}?label=tpm.key:APP-12"));
}

fn setting(source: &str, model: &str, mismatch: bool) -> Setting {
    Setting {
        at: at(6),
        model: model.to_owned(),
        effort: "high".to_owned(),
        source: source.to_owned(),
        mismatch,
        skewed: false,
    }
}

fn session_panel() -> SessionPanel {
    let relative = |name: Option<&str>, id: &str| Relative {
        id: id.to_owned(),
        name: name.map(str::to_owned),
        kind: Some("ai".to_owned()),
        link: "launched".to_owned(),
    };
    SessionPanel {
        as_of: NOW,
        id: "id-app-12-swe.1".to_owned(),
        name: "app-12-swe.1".to_owned(),
        kind: "ai".to_owned(),
        issuer: "test".to_owned(),
        cli: Some("claude".to_owned()),
        registered: at(6),
        task: Some("APP-12".to_owned()),
        on_axis: false,
        key: Some("APP-12".to_owned()),
        labels: [("tpm.role".to_owned(), "software-engineer".to_owned())].into(),
        present: true,
        inferred: false,
        presence: Some("entered".to_owned()),
        entered: Some(at(6)),
        exited: None,
        skewed: true,
        setting: Some(setting("observed", "claude-opus-5-6", false)),
        settings: vec![
            setting("requested", "claude-opus-5-6", false),
            setting("observed", "claude-sonnet-5-6", true),
        ],
        bindings: Vec::new(),
        events: vec![Event {
            at: at(7),
            sent_at: at(7),
            kind: "compacted".to_owned(),
            reason: None,
            source: None,
            detail: None,
            tokens: Some((900_000, 80_000)),
            skewed: false,
        }],
        family: Section::Ready(Family {
            ancestors: vec![
                relative(Some("person.1"), "id-person.1"),
                relative(Some("app-tpm.1"), "id-app-tpm.1"),
            ],
            children: vec![relative(None, "id-lost")],
            ..Family::default()
        }),
        usage: Section::Ready(Usage {
            window: graph().window,
            total: Total {
                sessions: 1,
                api_request_count: 40,
                cost: 5_000_000,
                helper_requests: 10,
                helper_cost: 1_000_000,
            },
            peaks: vec![
                Peak {
                    at: at(7),
                    tokens: 900_000,
                },
                Peak {
                    at: at(8),
                    tokens: 120_000,
                },
            ],
            long: Default::default(),
            cut: None,
        }),
    }
}

/// セッションのパネルを開いた画面。
fn of_session(panel: &SessionPanel) -> Harness<'static, App> {
    of_session_in(&graph(), panel)
}

/// 図 `graph` の、`panel` のセッションのパネルを開いた画面。
fn of_session_in(graph: &Graph, panel: &SessionPanel) -> Harness<'static, App> {
    let search = format!("?from={SINCE}&session={}", panel.id);
    let mut app = App::new(Lang::Ja, "/graph/network", &search);
    app.calm(true);
    let effects = app.take_effects();
    for effect in effects {
        let Effect::Fetch(fetch) = effect else {
            continue;
        };
        if fetch.url.starts_with(LANES) {
            app.answered(fetch.id, json(graph));
        } else if fetch.url.starts_with("/api/network/sessions/") {
            app.answered(fetch.id, json(panel));
        }
    }
    common::harness(app)
}

#[test]
fn director_の印の付いたセッションのパネルは_図と同じく_director_と出す() {
    let mut graph = graph();
    let tpm = graph
        .sessions
        .iter_mut()
        .find(|s| s.role.as_deref() == Some("tpm"))
        .unwrap();
    tpm.director = true;
    let panel = SessionPanel {
        id: tpm.id.clone(),
        name: tpm.name.clone(),
        labels: [("tpm.role".to_owned(), "tpm".to_owned())].into(),
        task: None,
        key: None,
        on_axis: true,
        ..session_panel()
    };
    let harness = of_session_in(&graph, &panel);
    // 見本の行と、パネルの役の字。
    assert_eq!(harness.query_all_by_label("Director").count(), 2);
    assert_eq!(harness.query_all_by_label("TPM").count(), 0);
}

#[test]
fn 使用量の図の横の線は_claude_code_のセッションの圧縮の窓() {
    let keys = "横の赤い線: 会話が自動で要約される目安";
    let harness = of_session(&session_panel());
    assert!(has(&harness, keys));
    // Codex のセッションには、Claude Code の窓が当たらないので、線を引かない（注もそう言う）。
    let codex = SessionPanel {
        cli: Some("codex".to_owned()),
        ..session_panel()
    };
    let harness = of_session(&codex);
    assert!(!has(&harness, keys));
    assert!(has(&harness, "要約の目安の線を引かない"));
}

#[test]
fn セッションのパネルに_今の様子と_使用量と_起こした線を出す() {
    let mut harness = of_session(&session_panel());
    for text in [
        // 今の値が、指定か実際かと、いつの物かも。
        "opus-5-6・high（実際。2026-11-22 18:34:56 に受けた）",
        "最大の total input tokens 900k",
        "claude",
        "最新: 登場",
        "時計のずれ",
        "額 $5.00・40 リクエスト（subagent の $1.00・10 リクエストを含む）",
        "起こした人から",
        "model と effort の履歴（2）",
        "出来事（1）",
        "id-lost",
    ] {
        assert!(has(&harness, text), "{text}");
    }
    // 細かい表は、開くまで出さない。
    assert!(!has(&harness, "実際（指定と違う）"));
    harness.get_by_label("model と effort の履歴（2）").click();
    harness.run();
    assert!(has(&harness, "実際（指定と違う）"));
    asked(&mut harness);
    harness
        .get_by_role_and_label(Kind::Link, "person.1")
        .click();
    harness.run();
    let (read, moved) = asked(&mut harness);
    assert!(moved[0].ends_with("&session=id-person.1"), "{moved:?}");
    assert_eq!(read.len(), 1, "{read:?}");
}

#[test]
fn 線と使用量を読めなくても_ほかの節は出す() {
    let mut panel = session_panel();
    let failed = Text::new("upstream-slow");
    panel.family = Section::Failed(failed.clone());
    panel.usage = Section::Failed(failed);
    let harness = of_session(&panel);
    let why = "読めません（時間内に答えがありません）";
    assert_eq!(harness.query_all_by_label_contains(why).count(), 2);
    harness.get_by_label_contains("opus-5-6・high");
}

#[test]
fn 起こした人の鎖は_後を継いだ所を書き分け_使用量へは_課題で絞って移る() {
    let mut panel = session_panel();
    let Section::Ready(family) = &mut panel.family else {
        unreachable!()
    };
    family.ancestors[0].link = "continued".to_owned();
    let mut harness = of_session(&panel);
    assert!(has(&harness, "→（引き継ぎ）→"));
    asked(&mut harness);
    let link = harness.get_by_role_and_label(Kind::Link, "使用量の画面");
    link.click();
    harness.run();
    let (_, moved) = asked(&mut harness);
    assert_eq!(moved, ["/usage/?label=tpm.key:APP-12"]);
}

#[test]
fn 課題の_key_の大小が違っても_図の筋を選ぶ() {
    let task = |key: &str| Pick::Task(key.to_owned());
    assert_eq!(task("app-12").settled(&graph()), task("APP-12"));
    assert_eq!(task("T-A1B2").settled(&graph()), task("t-a1b2"));
    // 図に無い課題は、そのまま。
    assert_eq!(task("app-99").settled(&graph()), task("app-99"));
}

#[test]
fn 今までの図は_知らせが無くても_1_分ごとに読み直す() {
    let mut harness = opened("", LANES, &graph());
    asked(&mut harness);
    let mut later = |seconds: f64| {
        let time = harness.ctx.input(|input| input.time) + seconds;
        harness.input_mut().time = Some(time);
        harness.run();
        asked(&mut harness).0.len()
    };
    assert_eq!(later(30.0), 0);
    assert_eq!(later(31.0), 1);
}

/// 10 日前に終わったセッションの図。
fn past() -> Graph {
    let mut graph = graph();
    let to = NOW - 240 * HOUR;
    graph.window = Window {
        from: to - 24 * HOUR,
        to,
    };
    graph
}

#[test]
fn 終わったセッションから決まった期間は_選びを外しても_終わりを保つ() {
    let id = "id-app-12-swe.1";
    let lanes = format!("{LANES}?session={id}");
    let mut harness = opened(&format!("?session={id}"), &lanes, &past());
    asked(&mut harness);
    harness.get_by_label("閉じる").click();
    harness.run();
    let (read, moved) = asked(&mut harness);
    // 秒の端数は、図を狭めないように、始めは前へ、終わりは後へ。
    let url = "/graph/network?from=2026-11-12T12:34&to=2026-11-13T12:35";
    assert_eq!((read, moved), (vec![], vec![url.to_owned()]));
}

#[test]
fn セッションを選んだまま_直近_24_時間を押すと_始めを書く() {
    let id = "id-app-12-swe.1";
    let lanes = format!("{LANES}?session={id}");
    let mut harness = opened(&format!("?session={id}"), &lanes, &past());
    asked(&mut harness);
    harness.get_by_label("直近 24 時間").click();
    harness.run();
    let (read, moved) = asked(&mut harness);
    assert_eq!(moved, [format!("/graph/network?from={SINCE}&session={id}")]);
    assert_eq!(read[0].1, format!("{LANES}?from={SINCE}"));
}

#[test]
fn 選んだ後に_ブラウザで戻っても_図は読み直さない() {
    let mut harness = opened("", LANES, &graph());
    harness.get_by_role_and_label(Kind::Link, "APP-12").click();
    harness.run();
    asked(&mut harness);
    for (search, panels) in [("", 0), (&*format!("?from={SINCE}&task=APP-12"), 1)] {
        harness.state_mut().moved("/graph/network", search);
        let (read, _) = asked(&mut harness);
        assert_eq!(read.len(), panels, "{search}: {read:?}");
        assert_eq!(harness.state().status()["network"], "ready");
    }
    // セッションだけの URL は、期間がそのセッションから決まるので、違う図。
    harness
        .state_mut()
        .moved("/graph/network", "?session=id-app-12-swe.1");
    assert_eq!(asked(&mut harness).0.len(), 2);
}

#[test]
fn 読み直しを待つ間に選んでも_知らせの分の読み直しは残る() {
    let mut harness = opened("", LANES, &graph());
    asked(&mut harness);
    let record = Notice::Event("message-record".to_owned(), "{}".to_owned());
    harness.state_mut().noticed(record);
    harness.run();
    // 読んだばかりなので、待つ。
    assert_eq!(asked(&mut harness).0, []);
    harness.get_by_role_and_label(Kind::Link, "APP-12").click();
    harness.run();
    let (read, _) = asked(&mut harness);
    assert_eq!(read.len(), 1, "{read:?}");
    let time = harness.ctx.input(|input| input.time) + 11.0;
    harness.input_mut().time = Some(time);
    harness.run();
    let (read, _) = asked(&mut harness);
    assert_eq!(read[0].1, format!("{LANES}?from={SINCE}"));
}

#[test]
fn 図の右のボタンのメニューは_指が離れても残り_押した物を開く() {
    let mut harness = opened("", LANES, &graph());
    let figure = harness.get_by_role_and_label(Kind::Canvas, "相関図").rect();
    let view = stage::whole(figure.aspect_ratio()).view(figure);
    let graph = graph();
    let stage = stage::build(&graph, &Look::default(), None);
    let on = (0..200).find_map(|n| {
        let at = figure.min + figure.size() * vec2((n % 20) as f32 / 20.0, (n / 20) as f32 / 10.0);
        match stage.hit(&view, at) {
            Some(What::Span { session, .. }) => Some((at, session)),
            _ => None,
        }
    });
    let (at, session) = on.expect("管が、どこかに在る");
    harness.event(egui::Event::PointerMoved(at));
    harness.run();
    // 説明の 1 行目は、指の下の物の名。
    let name = graph.sessions[session].name.clone();
    let named = |harness: &Harness<'_, App>| harness.query_all_by_label(&name).count();
    let before = named(&harness);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::default(),
        });
    }
    harness.run();
    // 説明は、メニューに重ねない。
    assert_eq!(named(&harness), before - 1);
    harness.event(egui::Event::PointerMoved(at + vec2(25.0, 15.0)));
    harness.run();
    harness.get_by_label("新しいタブで開く").click();
    harness.run();
    let id = &graph.sessions[session].id;
    let url = format!("/graph/network?from={SINCE}&session={id}");
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Open(url)), "{effects:?}");
}

#[test]
fn subagent_に割増の境の在る_model_が在れば_その図と黄の破線の注を出す() {
    use lightboard_core::usage::long::{Line, Panel};
    let heading = "subagent の、時ごとの最大の total input tokens";
    let keys = "黄の破線: 長い入力の割増の境";
    // 割増の境の在る行が無ければ、図も注も出さない。
    let harness = of_session(&session_panel());
    assert!(!has(&harness, heading));
    assert!(!has(&harness, keys));
    let mut panel = session_panel();
    let Section::Ready(usage) = &mut panel.usage else {
        unreachable!()
    };
    usage.long = Panel {
        helper: vec![Peak {
            at: at(7),
            tokens: 120_000,
        }],
        helper_line: Some(Line {
            model: "claude-haiku-5-5".to_owned(),
            tokens: 100_000,
            terms: "usage-long-terms-haiku".to_owned(),
        }),
        helper_hours: vec![at(7)],
        ..Panel::default()
    };
    let harness = of_session(&panel);
    assert!(has(&harness, heading));
    assert!(has(&harness, keys));
}

#[test]
fn 相関図には_床と板を置かない() {
    let stage = stage::build(&graph(), &Look::default(), None);
    assert!(!stage.scene.beams.is_empty());
    assert!(stage.scene.patches.is_empty());
}
