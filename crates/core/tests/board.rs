//! 現況の計算（[`lightboard_core::board`]）: 宛先の名と、今居るメンバーの結び・返事待ち・片付いた物の数。data は作り物。
use std::collections::HashMap;

use lightboard_core::board::{
    BUSY, Board, Flow, Member, Messages, Pace, Present, STUCK, Shelf, Source, Still, Wait,
    WaitKind, Work, build, pace, still,
};
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::lanes::Row;
use lightboard_core::messages::{Message, WAITING};
use lightboard_core::org::{Org, Tier, same_project};
use lightboard_core::section::Section;
use lightboard_core::tasks::{Answerer, Left, Status, Waiting};
use lightboard_core::text::Text;

fn row(id: &str, role: &str, key: Option<&str>, received: i64) -> Row {
    let mut labels = HashMap::from([
        ("tpm.project".to_owned(), "/w/garden".to_owned()),
        ("tpm.role".to_owned(), role.to_owned()),
    ]);
    labels.extend(key.map(|key| ("tpm.key".to_owned(), key.to_owned())));
    Row {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: "ai".to_owned(),
        labels,
        present: true,
        received,
        ..Row::default()
    }
}

/// 待ちも、道具の呼びの記録も無いセッション。
fn quiet(row: Row) -> Present {
    Present {
        row,
        wait: None,
        active: None,
    }
}

fn wait(kind: WaitKind, changed: i64) -> Wait {
    Wait {
        kind,
        text: None,
        hand: false,
        changed,
        skewed: false,
    }
}

fn message(id: &str, heading: &str, from: &str, to: &str, sent_at: i64) -> Message {
    let key = if to == "tpm" { from } else { to };
    Message {
        project: "-w-garden".to_owned(),
        id: id.to_owned(),
        key: Some(key.to_owned()),
        heading: heading.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        text: format!("【{heading}】 {id} の中身"),
        sent_at,
        state: "delivered".to_owned(),
        delivered_at: Some(sent_at),
        via: None,
        deliveries: Some(1),
        reply_to: None,
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
        updated_at: sent_at,
    }
}

fn crew() -> Vec<Row> {
    vec![
        row("lead", "tpm", None, 1),
        row("maker", "software-engineer", Some("T-1"), 2),
        row("reader", "staff-engineer", Some("T-1.staff"), 3),
        row("keeper", "devops-engineer", Some("devops"), 4),
    ]
}

fn board(rows: Vec<Row>, recent: Vec<Message>, undelivered: Vec<Message>) -> Board {
    build(source(rows, recent, undelivered))
}

fn source(rows: Vec<Row>, recent: Vec<Message>, undelivered: Vec<Message>) -> Source {
    Source {
        now: 1000,
        sessions: Section::Ready(rows.into_iter().map(quiet).collect()),
        messages: Section::Ready(Messages {
            from: 0,
            partial: false,
            recent,
            undelivered,
            cut: false,
        }),
        since: None,
        left: Left::default(),
        pages: Section::Ready(Shelf::default()),
        ci: None,
        work: Section::Ready((Vec::new(), false)),
        org: Org::default(),
    }
}

fn members_of(board: &Board) -> &[Member] {
    board.members.ready().unwrap()
}

fn flow_of(board: &Board) -> &Flow {
    board.messages.ready().unwrap()
}

#[test]
fn メンバーは_今の受け持ちの上のメンバーに結ぶ() {
    let board = board(crew(), vec![], vec![]);
    let of = |id: &str| members_of(&board).iter().find(|m| m.id == id).unwrap();
    let lead = |id: &str| of(id).lead.as_deref();
    assert_eq!(lead("lead"), None);
    assert_eq!(lead("maker"), Some("lead"));
    assert_eq!(lead("reader"), Some("maker"));
    assert_eq!(lead("keeper"), Some("lead"));
    assert_eq!(of("reader").task.as_deref(), Some("T-1"));
    assert_eq!(of("lead").address.as_deref(), Some("tpm"));
}

#[test]
fn 止まっている時間は_道具の呼びと待ちの替わりの_新しい方から数える() {
    let now = 1_000_000;
    let since = |since, told| Some(Still { since, told });
    let changed = wait(WaitKind::Work, 400_000);
    let of = |wait: Option<&Wait>, active| still(now, wait, active);
    assert_eq!(of(Some(&changed), Some(700_000)), since(700_000, false));
    assert_eq!(of(Some(&changed), Some(100_000)), since(400_000, false));
    assert_eq!(of(None, Some(700_000)), since(700_000, false));
    // 道具の呼びの記録が無ければ、この状態になってからの時間だと分かるように。
    assert_eq!(of(Some(&changed), None), since(400_000, true));
    // 分からない: どちらも無い・替えた時計が進んでいる・今より先。
    assert_eq!(of(None, None), None);
    let skewed = Wait {
        skewed: true,
        ..changed.clone()
    };
    assert_eq!(of(Some(&skewed), Some(700_000)), None);
    assert_eq!(of(Some(&changed), Some(now + 60_001)), None);
    // 時計の少しの違いは、今とみなす。
    assert_eq!(of(None, Some(now + 60_000)), since(now, false));
}

#[test]
fn 長く止まっているとするのは_作業中のメンバーだけ() {
    let now = 100 * 60_000;
    let of = |wait: Option<Wait>, active| pace(now, wait.as_ref(), active);
    let old = Some(now - STUCK);
    let work = || Some(wait(WaitKind::Work, 0));
    assert_eq!(of(work(), old), Pace::Stuck);
    assert_eq!(of(work(), Some(now - STUCK + 1)), Pace::Quiet);
    // 相手を待っている・待ちを言っていない・道具の呼びの記録が無い（動いていても分からない）。
    assert_eq!(of(Some(wait(WaitKind::Tpm, 0)), old), Pace::Quiet);
    assert_eq!(of(None, old), Pace::Quiet);
    assert_eq!(of(work(), None), Pace::Quiet);
    // 手を動かしているかは、最後の道具の呼びで決める。
    assert_eq!(of(None, Some(now - BUSY + 1)), Pace::Busy);
    assert_eq!(of(None, Some(now - BUSY)), Pace::Quiet);
    assert_eq!(of(Some(wait(WaitKind::Work, now)), None), Pace::Quiet);
}

#[test]
fn 知らない種類の待ちは_ほかの物にする() {
    let known = ["work", "pm", "tpm", "review", "lead", "other", "x", ""];
    let expected = [
        WaitKind::Work,
        WaitKind::Pm,
        WaitKind::Tpm,
        WaitKind::Review,
        WaitKind::Lead,
        WaitKind::Other,
        WaitKind::Other,
        WaitKind::Other,
    ];
    assert_eq!(known.map(WaitKind::parse), expected);
}

#[test]
fn ceo_の待ちは_前の_pm_の待ちと同じに読む() {
    assert_eq!(WaitKind::parse("ceo"), WaitKind::Pm);
    assert_eq!(WaitKind::parse("pm"), WaitKind::Pm);
    assert_eq!(WaitKind::parse("CEO"), WaitKind::Other);
}

#[test]
fn 同じ名のセッションが_いくつも居れば_後から来た方に結ぶ() {
    let mut rows = crew();
    rows.push(row("next-lead", "tpm", None, 9));
    let board = board(rows, vec![message("m", "done", "T-1", "tpm", 10)], vec![]);
    let maker = members_of(&board).iter().find(|m| m.id == "maker");
    assert_eq!(maker.unwrap().lead.as_deref(), Some("next-lead"));
    let hop = &flow_of(&board).recent[0];
    assert_eq!(hop.to_id.as_deref(), Some("next-lead"));
}

#[test]
fn 交代の途中の_同じ名の_2_人は_どちらも同じ上に結ぶ() {
    let mut rows = crew();
    rows.push(row("next-lead", "tpm", None, 9));
    rows.push(row("next-maker", "software-engineer", Some("T-1"), 10));
    let board = board(rows, vec![], vec![]);
    let leads: Vec<_> = members_of(&board)
        .iter()
        .map(|m| (m.id.as_str(), m.lead.as_deref()))
        .collect();
    let expected = [
        ("lead", None),
        ("maker", Some("next-lead")),
        ("reader", Some("next-maker")),
        ("keeper", Some("next-lead")),
        ("next-lead", None),
        ("next-maker", Some("next-lead")),
    ];
    assert_eq!(leads, expected);
}

#[test]
fn 送り手は_記録にセッションの_id_が在れば_名でなくそれで結ぶ() {
    let by = |id: &str, at| Message {
        sender: Some(id.to_owned()),
        ..message(id, "notify", "tpm", "T-1", at)
    };
    let mut rows = crew();
    rows.push(row("next-lead", "tpm", None, 9));
    let recent = vec![
        by("next-lead", 3),
        by("lead", 2),
        // もう居ない、前のメンバーが送った物。
        by("gone-lead", 1),
    ];
    let board = board(rows, recent, vec![]);
    let from = flow_of(&board).recent.iter().map(|h| h.from_id.as_deref());
    let expected = [Some("next-lead"), Some("lead"), None];
    assert_eq!(from.collect::<Vec<_>>(), expected);
}

#[test]
fn 課題のメンバーが去って_ほかの者だけが残った課題は_一覧と同じに済みになる() {
    let rows = vec![
        row("lead", "tpm", None, 1),
        row("reader", "staff-engineer", Some("T-1.staff"), 3),
    ];
    let recent = vec![message("m", "ask-tpm", "T-1", "tpm", 20)];
    let board = build(Source {
        left: Left::new([("/w/garden", "T-1", Some(30))]),
        ..source(rows, recent, vec![])
    });
    let status = flow_of(&board).tasks[0].status;
    assert_eq!(status, Status::Done);
}

#[test]
fn repo_のメンバーだけが居る課題も_返事待ちに出す() {
    let rows = vec![row("api", "software-engineer", Some("T-1.api"), 1)];
    let recent = vec![message("m", "ask-tpm", "T-1.api", "tpm", 20)];
    let board = board(rows, recent, vec![]);
    let flow = flow_of(&board);
    assert_eq!(flow.tasks.len(), 1);
    assert_eq!(flow.tasks[0].key, "T-1");
    assert!(matches!(flow.tasks[0].status, Status::Waiting(_)));
}

#[test]
fn 送り手と受け手を_同じ_project_の今居るメンバーに結ぶ() {
    let other = Message {
        project: "-w-pond".to_owned(),
        ..message("m-1", "notify", "tpm", "T-1", 5)
    };
    let recent = vec![
        message("m-3", "ask-review", "T-1", "T-1.staff", 30),
        message("m-2", "brief", "tpm", "T-2", 20),
        other,
    ];
    let board = board(crew(), recent, vec![]);
    let ends: Vec<_> = flow_of(&board)
        .recent
        .iter()
        .map(|hop| (hop.from_id.as_deref(), hop.to_id.as_deref()))
        .collect();
    let expected = [
        (Some("maker"), Some("reader")),
        (Some("lead"), None),
        (None, None),
    ];
    assert_eq!(ends, expected);
    assert_eq!(flow_of(&board).recent[0].head, "m-3 の中身");
}

#[test]
fn ほかの_project_の_tpm_へ送った物は_受け手に結ばない() {
    // 記録の受け手の tpm は、送った側の TPM メンバーと同じ名だが、宛先はほかの project の TPM メンバー。
    let recent = vec![
        message("m-3", "notify-other-tpm", "tpm", "tpm", 30),
        message("m-2", "ask-other-tpm", "tpm", "tpm", 20),
        message("m-1", "notify", "tpm", "tpm", 10),
    ];
    let board = board(crew(), recent, vec![]);
    let ends: Vec<_> = flow_of(&board)
        .recent
        .iter()
        .map(|hop| (hop.from_id.as_deref(), hop.to_id.as_deref()))
        .collect();
    let expected = [
        (Some("lead"), None),
        (Some("lead"), None),
        (Some("lead"), Some("lead")),
    ];
    assert_eq!(ends, expected);
}

#[test]
fn 答える番は_答える者の_id_に結び_ほかの_project_の_tpm_は宛先の_project_が在る時だけ結ぶ() {
    let mut rows = crew();
    let mut other = row("far-lead", "tpm", None, 5);
    other
        .labels
        .insert("tpm.project".to_owned(), "/w/orchard".to_owned());
    rows.push(other);
    let toward = |message: Message, project: &str| Message {
        to_project: Some(project.to_owned()),
        ..message
    };
    let recent = vec![
        message("q4", "ask-other-tpm", "tpm", "tpm", 40),
        toward(
            message("q3", "ask-other-tpm", "tpm", "tpm", 30),
            "-w-orchard",
        ),
        message("q2", "ask-review", "T-1", "T-1.staff", 20),
        message("q1", "ask-pm", "T-1", "tpm", 10),
    ];
    let board = board(rows, recent, vec![]);
    let flow = flow_of(&board);
    let ends = |key: &str| -> Vec<(Answerer, Option<String>, Option<String>)> {
        let task = flow.tasks.iter().find(|t| t.key == key).unwrap();
        let turns = task.turns.iter();
        turns
            .map(|t| (t.answerer, t.from_id.clone(), t.to_id.clone()))
            .collect()
    };
    let id = |s: &str| Some(s.to_owned());
    assert_eq!(
        ends("T-1"),
        [
            (Answerer::Pm, id("maker"), None),
            (Answerer::Review, id("maker"), id("reader")),
        ]
    );
    // TPM メンバー自身の問い（Key tpm）。宛先の project の無い前の記録は、答える者に結ばない。
    assert_eq!(
        ends("tpm"),
        [
            (Answerer::OtherTpm, id("lead"), id("far-lead")),
            (Answerer::OtherTpm, id("lead"), None),
        ]
    );
    // 飛ぶメッセージも、宛先の project の TPM メンバーへ。
    let hop = flow.recent.iter().find(|hop| hop.id == "q3").unwrap();
    assert_eq!(hop.to_id.as_deref(), Some("far-lead"));
}

#[test]
fn 返事待ちは_メンバーの居る課題だけ() {
    let recent = vec![
        message("m-2", "ask-tpm", "T-1", "tpm", 20),
        message("m-1", "ask-tpm", "T-9", "tpm", 10),
    ];
    let board = board(crew(), recent, vec![]);
    let tasks = &flow_of(&board).tasks;
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].key, "T-1");
    let waiting = Waiting {
        holder: Holder::Tpm,
        since: 20,
        count: 1,
    };
    assert_eq!(tasks[0].status, Status::Waiting(waiting));
}

#[test]
fn 届いていない物は_古い順() {
    let late = |id: &str, at| Message {
        state: WAITING.to_owned(),
        ..message(id, "notify", "tpm", "T-1", at)
    };
    let board = board(crew(), vec![], vec![late("b", 9), late("a", 3)]);
    let ids = flow_of(&board)
        .undelivered
        .iter()
        .map(|h| (h.id.as_str(), h.waiting));
    assert_eq!(ids.collect::<Vec<_>>(), [("a", true), ("b", true)]);
}

#[test]
fn セッションを読めなくても_流れは出す() {
    let why = Text::new("upstream-slow");
    let board = build(Source {
        now: 0,
        sessions: Section::Failed(why.clone()),
        messages: Section::Ready(Messages {
            from: 0,
            partial: false,
            recent: vec![message("m", "done", "T-1", "tpm", 1)],
            undelivered: vec![],
            cut: false,
        }),
        since: None,
        left: Left::default(),
        pages: Section::Failed(why.clone()),
        ci: None,
        work: Section::Failed(why),
        org: Org::default(),
    });
    assert!(board.members.failed().is_some());
    assert_eq!(flow_of(&board).recent.len(), 1);
}

#[test]
fn 片付いた物は_種類ごとに数え_思わぬ出来事は並べない() {
    let work = |id: &str, kind: &str, at| Work {
        id: id.to_owned(),
        kind: kind.to_owned(),
        at,
        ..Work::default()
    };
    let all = vec![
        work("a", "merged", 1),
        work("b", "incident", 2),
        work("c", "review", 3),
        work("d", "merged", 4),
    ];
    let board = build(Source {
        now: 0,
        sessions: Section::Failed(Text::new("upstream-slow")),
        messages: Section::Failed(Text::new("upstream-slow")),
        since: None,
        left: Left::default(),
        pages: Section::Failed(Text::new("upstream-slow")),
        ci: None,
        work: Section::Ready((all, false)),
        org: Org::default(),
    });
    let done = board.work.ready().unwrap();
    assert_eq!((done.merged, done.done), (2, 0));
    assert_eq!((done.reviews, done.incidents), (1, 1));
    let ids: Vec<&str> = done.recent.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["d", "c", "a"]);
}

#[test]
fn 道は_最後に動いたのが_2_時間の内の物だけを載せ_端を今居るメンバーに結ぶ() {
    let on = |message: Message, route: &str, by: &str| Message {
        route_id: Some(route.to_owned()),
        cause_by: Some(by.to_owned()),
        ..message
    };
    let hour = 60 * 60 * 1000;
    let recent = vec![
        on(message("q", "ask-tpm", "T-1", "tpm", 900), "q", "opened"),
        Message {
            reply_to: Some("q".to_owned()),
            ..on(message("a", "answer", "tpm", "T-1", 950), "q", "reply")
        },
        // 3 時間前に最後に動いた道は載せない。
        on(
            message("old", "ask-tpm", "T-1", "tpm", 1000 - 3 * hour),
            "old",
            "opened",
        ),
    ];
    let board = board(crew(), recent, vec![]);
    let routes = &flow_of(&board).routes;
    assert_eq!(routes.len(), 1);
    let ends: Vec<_> = routes[0]
        .steps
        .iter()
        .map(|s| (s.from.id.as_deref(), s.to.id.as_deref()))
        .collect();
    assert_eq!(
        ends,
        [(Some("maker"), Some("lead")), (Some("lead"), Some("maker"))]
    );
}

/// 組織の段の試験の、project を名指したセッション。
fn placed(id: &str, role: &str, key: Option<&str>, project: &str, received: i64) -> Row {
    let mut row = row(id, role, key, received);
    row.labels
        .insert("tpm.project".to_owned(), project.to_owned());
    row
}

fn company() -> Vec<Row> {
    vec![
        placed("boss", "tpm", None, "/w/hq", 1),
        placed("shared", "devops-engineer", Some("devops"), "/w/hq", 2),
        placed("lead", "tpm", None, "/w/garden", 3),
        placed("maker", "software-engineer", Some("T-1"), "/w/garden", 4),
        placed("lead2", "tpm", None, "/w/orchard", 5),
        placed("audit", "auditor", Some("audit"), "/w/garden", 6),
    ]
}

/// メンバーごとの（id・上のメンバー・段）。
fn ranks(org: Org) -> Vec<(String, Option<String>, Option<Tier>)> {
    let board = build(Source {
        org,
        ..source(company(), Vec::new(), Vec::new())
    });
    let members = members_of(&board);
    members
        .iter()
        .map(|m| (m.id.clone(), m.lead.clone(), m.tier))
        .collect()
}

fn rank(
    id: &str,
    lead: Option<&str>,
    tier: Option<Tier>,
) -> (String, Option<String>, Option<Tier>) {
    (id.to_owned(), lead.map(str::to_owned), tier)
}

#[test]
fn 組織の段の設定が在れば_ほかの_project_の_tpm_を_director_に結び_auditor_を_ceo_の横にする() {
    let org = Org {
        director: Some("hq".to_owned()),
    };
    assert_eq!(
        ranks(org),
        [
            // Director の上は無い（CEO の直下）。自分の project の TPM を自分の下にしない。
            rank("boss", None, Some(Tier::Director)),
            // 上に立つ project のほかのメンバーは、今までどおりその TPM（Director）の下。
            rank("shared", Some("boss"), None),
            rank("lead", Some("boss"), None),
            rank("maker", Some("lead"), None),
            rank("lead2", Some("boss"), None),
            rank("audit", None, Some(Tier::BesideCeo)),
        ]
    );
}

#[test]
fn 組織の段の設定が無ければ_今までどおり_上下は_project_の中だけ() {
    assert_eq!(
        ranks(Org::default()),
        [
            rank("boss", None, None),
            rank("shared", Some("boss"), None),
            rank("lead", None, None),
            rank("maker", Some("lead"), None),
            rank("lead2", None, None),
            rank("audit", Some("lead"), None),
        ]
    );
}

#[test]
fn 名指した_project_に_tpm_が居なければ_ほかの_tpm_の上は無いまま_壊れない() {
    let org = Org {
        director: Some("nowhere".to_owned()),
    };
    assert_eq!(
        ranks(org),
        [
            rank("boss", None, None),
            rank("shared", Some("boss"), None),
            rank("lead", None, None),
            rank("maker", Some("lead"), None),
            rank("lead2", None, None),
            rank("audit", None, Some(Tier::BesideCeo)),
        ]
    );
}

#[test]
fn 設定の_project_の名は_folder_の最後の段か全部で合わせ_段は_スラッシュで切る() {
    let folder = "/home/ann/projects/web-capture";
    assert!(same_project(folder, "web-capture"));
    assert!(same_project(folder, "/home/ann/projects/web-capture"));
    assert!(same_project(folder, "/home/ann/projects/web-capture/"));
    // 記録の project の名の形（/ などを - にした物）でも書ける。
    assert!(same_project(folder, "-home-ann-projects-web-capture"));
    // 段の途中や、- で切れる所だけでは合わない。
    assert!(!same_project(folder, "capture"));
    assert!(!same_project(folder, "eb-capture"));
    assert!(!same_project(folder, "projects/web-capture"));
    assert!(!same_project(folder, ""));
    assert!(!same_project(folder, "/"));
}

#[test]
fn 名が_2_つの_project_に合えば_どちらも_director_にしない() {
    let mut rows = company();
    rows.push(placed("boss2", "tpm", None, "/v/hq", 7));
    let board = build(Source {
        org: Org {
            director: Some("hq".to_owned()),
        },
        ..source(rows, Vec::new(), Vec::new())
    });
    let members = members_of(&board);
    let director = members.iter().filter(|m| m.tier == Some(Tier::Director));
    assert_eq!(director.count(), 0);
    assert!(
        members
            .iter()
            .filter(|m| m.role.as_deref() == Some("tpm"))
            .all(|m| m.lead.is_none())
    );
    // 設定は在るので、Auditor は CEO の横のまま。
    let audit = members.iter().find(|m| m.id == "audit").unwrap();
    assert_eq!(audit.tier, Some(Tier::BesideCeo));
}

#[test]
fn director_との見出しも宛先の_project_の_tpm_に結び_上へは_director_へ_下へは_director_から() {
    let mut rows = crew();
    let mut boss = row("boss", "tpm", None, 5);
    boss.labels
        .insert("tpm.project".to_owned(), "/w/hq".to_owned());
    rows.push(boss);
    let toward = |message: Message, project: &str| Message {
        to_project: Some(project.to_owned()),
        ..message
    };
    let from_hq = |message: Message| Message {
        project: "-w-hq".to_owned(),
        ..message
    };
    let recent = vec![
        from_hq(toward(
            message("i", "instruct", "tpm", "tpm", 20),
            "-w-garden",
        )),
        toward(message("u", "ask-director", "tpm", "tpm", 10), "-w-hq"),
    ];
    let board = board(rows, recent, vec![]);
    let flow = flow_of(&board);
    let ends: Vec<(&str, Option<&str>, Option<&str>)> = flow
        .recent
        .iter()
        .map(|hop| {
            (
                hop.id.as_str(),
                hop.from_id.as_deref(),
                hop.to_id.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        ends,
        [
            ("i", Some("boss"), Some("lead")),
            ("u", Some("lead"), Some("boss"))
        ]
    );
    let turns: Vec<(Answerer, Option<&str>, Option<&str>)> = flow
        .tasks
        .iter()
        .flat_map(|task| &task.turns)
        .map(|t| (t.answerer, t.from_id.as_deref(), t.to_id.as_deref()))
        .collect();
    assert!(
        turns.contains(&(Answerer::OtherTpm, Some("lead"), Some("boss"))),
        "{turns:?}"
    );
    assert!(
        turns.contains(&(Answerer::OtherTpm, Some("boss"), Some("lead"))),
        "{turns:?}"
    );
}
