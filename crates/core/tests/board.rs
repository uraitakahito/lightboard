//! 現況の計算（[`lightboard_core::board`]）: 宛先の名と、今居るメンバーの結び・返事待ち・片付いた物の数。data は作り物。
use std::collections::HashMap;

use lightboard_core::board::{
    BUSY, Board, Flow, Member, Messages, Pace, Permit, Present, STUCK, Shelf, Source, Still, Wait,
    WaitKind, Work, build, pace, permit_wait, still, tasks_of,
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
        merges_since: 0,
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
        merges_since: 0,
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
        merges_since: 0,
        org: Org::default(),
    });
    let done = board.work.ready().unwrap();
    assert_eq!((done.merged, done.done), (2, 0));
    assert_eq!((done.reviews, done.incidents), (1, 1));
    let ids: Vec<&str> = done.recent.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["d", "c", "a"]);
}

#[test]
fn 片付いた物は_project_と種類ごとに_1_時間ごとに数え_60_件を越えても数える() {
    const HOUR: i64 = 60 * 60 * 1000;
    let now = 100 * HOUR;
    let work = |n: usize, kind: &str, project: Option<&str>, ago: i64| Work {
        id: format!("w{n}"),
        kind: kind.to_owned(),
        at: now - ago,
        project: project.map(str::to_owned),
        ..Work::default()
    };
    // 70 件の merge（60 件を越える）を 0〜1 時間前に、ほかの種類と project を少し。
    let mut all: Vec<Work> = (0..70)
        .map(|n| work(n, "merged", Some("-p-ai"), 10))
        .collect();
    all.push(work(70, "review", Some("-p-ai"), 23 * HOUR + 5));
    all.push(work(71, "done", Some("-p-web"), 2 * HOUR));
    all.push(work(72, "incident", Some("-p-ai"), 10));
    all.push(work(73, "merged", None, 10));
    all.push(work(74, "merged", Some("-p-ai"), 25 * HOUR));
    let board = build(Source {
        now,
        sessions: Section::Failed(Text::new("upstream-slow")),
        messages: Section::Failed(Text::new("upstream-slow")),
        since: None,
        left: Left::default(),
        pages: Section::Failed(Text::new("upstream-slow")),
        ci: None,
        work: Section::Ready((all, false)),
        merges_since: 0,
        org: Org::default(),
    });
    let done = board.work.ready().unwrap();
    assert_eq!(done.recent.len(), 60);
    let find = |project: &str, kind: &str| {
        let row = done
            .tally
            .iter()
            .find(|t| t.project == project && t.kind == kind);
        row.map(|t| t.hours.clone())
    };
    let ai = find("-p-ai", "merged").unwrap();
    assert_eq!((ai.len(), ai[0], ai.iter().sum::<usize>()), (24, 70, 70));
    assert_eq!(find("-p-ai", "review").unwrap()[23], 1);
    assert_eq!(find("-p-web", "done").unwrap()[2], 1);
    // 思わぬ出来事と、project の分からない行は数えない（24 時間より古い行も）。
    assert!(find("-p-ai", "incident").is_none());
    assert_eq!(done.tally.len(), 3);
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
fn managing_editor_は_auditor_と同じく_組織が在れば_ceo_の横_無ければ_班の_tpm_の下() {
    // Director の project に居て、名簿の上は ceo（roster の常駐の役）。
    let mut editor = placed(
        "editor",
        "managing-editor",
        Some("managing-editor"),
        "/w/hq",
        7,
    );
    editor
        .labels
        .insert("tpm.boss".to_owned(), "ceo".to_owned());
    let of = |org: Org| {
        let mut rows = company();
        rows.push(editor.clone());
        let board = build(Source {
            org,
            ..source(rows, Vec::new(), Vec::new())
        });
        let members = members_of(&board);
        let m = members.iter().find(|m| m.id == "editor").unwrap();
        (m.lead.clone(), m.tier)
    };
    let org = Org {
        director: Some("hq".to_owned()),
    };
    assert_eq!(of(org), (None, Some(Tier::BesideCeo)));
    assert_eq!(of(Org::default()), (Some("boss".to_owned()), None));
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
        // Director への頼みは Director が答える番。Director からの指示は、受けた TPM が答える番（t-rjfm）。
        turns.contains(&(Answerer::Director, Some("lead"), Some("boss"))),
        "{turns:?}"
    );
    assert!(
        turns.contains(&(Answerer::Tpm, Some("boss"), Some("lead"))),
        "{turns:?}"
    );
}

/// 組織（roster の t-wr54 の形）の名。組織の中のメッセージの記録の project と、ラベル `tpm.org` の値。
const ORG_NAME: &str = "org--w-engineering";

/// 組織の中のセッション: 宛先は名簿の Key（`director`・`tpm/<班>`・課題の Key）、ラベル `tpm.org` が在る。`boss` は、ラベル
/// `tpm.boss`（roster が名簿の行の boss から付ける。前の版のセッションには無い）。
fn in_org(id: &str, role: &str, key: &str, folder: &str, boss: Option<&str>, received: i64) -> Row {
    let mut row = placed(id, role, Some(key), folder, received);
    row.labels.insert("tpm.org".to_owned(), ORG_NAME.to_owned());
    if let Some(boss) = boss {
        row.labels.insert("tpm.boss".to_owned(), boss.to_owned());
    }
    row
}

/// 組織のメンバー。`labelled` なら、みなにラベル `tpm.boss` を付ける（名簿の boss のまま。Staff は班の TPM、Auditor は ceo）。
fn organization(labelled: bool) -> Vec<Row> {
    let boss = |value: &'static str| labelled.then_some(value);
    vec![
        in_org(
            "director",
            "director",
            "director",
            "/w/engineering",
            boss("ceo"),
            1,
        ),
        in_org(
            "devops",
            "devops-engineer",
            "devops",
            "/w/engineering",
            boss("director"),
            2,
        ),
        in_org("tpm-ai", "tpm", "tpm/ai", "/w/ai", boss("director"), 3),
        in_org(
            "tpm-web",
            "tpm",
            "tpm/web-capture",
            "/w/web-capture",
            boss("director"),
            4,
        ),
        in_org(
            "swe",
            "software-engineer",
            "t-rjfm",
            "/w/ai",
            boss("tpm/ai"),
            5,
        ),
        in_org(
            "staff",
            "staff-engineer",
            "t-rjfm.staff",
            "/w/ai",
            boss("tpm/ai"),
            6,
        ),
        in_org(
            "audit",
            "auditor",
            "audit",
            "/w/engineering",
            boss("ceo"),
            7,
        ),
    ]
}

fn ranks_of(rows: Vec<Row>) -> Vec<(String, Option<String>, Option<Tier>)> {
    let board = board(rows, Vec::new(), Vec::new());
    let members = members_of(&board);
    members
        .iter()
        .map(|m| (m.id.clone(), m.lead.clone(), m.tier))
        .collect()
}

/// 組織の正しい形（ラベルの有る無しに依らず同じ）。
fn organized() -> Vec<(String, Option<String>, Option<Tier>)> {
    vec![
        // 役 director は、設定に依らず Director（CEO の直下）。
        rank("director", None, Some(Tier::Director)),
        // 共通の DevOps は、Director の project のメンバーなので Director の下。
        rank("devops", Some("director"), None),
        // 班の TPM は Director の下。
        rank("tpm-ai", Some("director"), None),
        rank("tpm-web", Some("director"), None),
        // 課題のメンバーは班の TPM の下（宛先が tpm/ai でも結ぶ）。
        rank("swe", Some("tpm-ai"), None),
        // Staff は課題のメンバーの下（名簿の boss は班の TPM だが、画面の上は課題のメンバー）。
        rank("staff", Some("swe"), None),
        // Auditor は CEO の横（名簿の boss は ceo だが、直下にしない）。
        rank("audit", None, Some(Tier::BesideCeo)),
    ]
}

#[test]
fn 組織は_ラベルの無いセッションでも_役と班から推して_正しい形に結ぶ() {
    assert_eq!(ranks_of(organization(false)), organized());
}

#[test]
fn 組織は_ラベル_tpm_boss_の在るセッションでも_同じ形になり_staff_と_auditor_は名簿の上に動かされない()
 {
    assert_eq!(ranks_of(organization(true)), organized());
}

#[test]
fn ラベルの在る者と無い者が混ざっても_形は崩れない() {
    let mut rows = organization(false);
    // 起こし直した班の TPM と課題のメンバーだけにラベルが付いた。
    rows[2]
        .labels
        .insert("tpm.boss".to_owned(), "director".to_owned());
    rows[4]
        .labels
        .insert("tpm.boss".to_owned(), "tpm/ai".to_owned());
    assert_eq!(ranks_of(rows), organized());
}

#[test]
fn 課題のメンバーが居ない間の_staff_は班の_tpm_の下() {
    for labelled in [false, true] {
        let rows: Vec<Row> = organization(labelled)
            .into_iter()
            .filter(|row| row.id != "swe")
            .collect();
        let ranks = ranks_of(rows);
        let staff = ranks.iter().find(|(id, ..)| id == "staff").unwrap();
        assert_eq!(staff.1.as_deref(), Some("tpm-ai"), "labelled={labelled}");
    }
}

#[test]
fn ラベルの上が今居なければ_推しに戻る() {
    let mut rows = organization(false);
    // 上の行の Key が、今居ない者を指す（交代の途中など）。
    rows[4]
        .labels
        .insert("tpm.boss".to_owned(), "tpm/gone".to_owned());
    assert_eq!(ranks_of(rows), organized());
}

/// 組織の中のメッセージ（記録の project は組織の名、宛先は名簿の Key）。
fn org_message(id: &str, heading: &str, [from, to]: [&str; 2], key: &str, sent_at: i64) -> Message {
    Message {
        project: ORG_NAME.to_owned(),
        key: Some(key.to_owned()),
        ..message(id, heading, from, to, sent_at)
    }
}

/// 班の TPM が Director との道で送った記録の、本物の形: Key が無い（班の TPM の Key `tpm/<班>` は、置き場が Key に受けない
/// `/` を含むので、roster が写す時に外す。roster の t-y9w8）。送り手は `tpm/<班>`。
fn team_tpm_message(id: &str, heading: &str, [from, to]: [&str; 2], sent_at: i64) -> Message {
    Message {
        project: ORG_NAME.to_owned(),
        key: None,
        ..message(id, heading, from, to, sent_at)
    }
}

#[test]
fn 組織の中のメッセージは_名簿の_key_の宛先で受け手に結ぶ() {
    let recent = vec![
        team_tpm_message("r", "report-director", ["tpm/ai", "director"], 50),
        org_message("d", "done", ["t-rjfm", "tpm/ai"], "t-rjfm", 40),
        org_message("b", "brief", ["tpm/ai", "t-rjfm"], "t-rjfm", 30),
        org_message(
            "i",
            "instruct",
            ["director", "tpm/web-capture"],
            "director",
            20,
        ),
        org_message("a", "ask-review", ["t-rjfm", "t-rjfm.staff"], "t-rjfm", 10),
    ];
    let board = board(organization(false), recent, vec![]);
    let ends: Vec<(&str, Option<&str>, Option<&str>)> = flow_of(&board)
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
            ("r", Some("tpm-ai"), Some("director")),
            ("d", Some("swe"), Some("tpm-ai")),
            ("b", Some("tpm-ai"), Some("swe")),
            ("i", Some("director"), Some("tpm-web")),
            ("a", Some("swe"), Some("staff")),
        ]
    );
}

#[test]
fn 組織の中の答える番は_director_の番と_受けた_tpm_の番に分けて結び_課題を残す() {
    let recent = vec![
        // 班の TPM から Director への頼み（返事がまだ。本物の形の、Key の無い記録）。
        team_tpm_message("u", "ask-director", ["tpm/ai", "director"], 30),
        // Director から班の TPM への指示（返事がまだ）。
        org_message(
            "i",
            "instruct",
            ["director", "tpm/web-capture"],
            "director",
            20,
        ),
        // 課題のメンバーから班の TPM への問い（返事がまだ）。
        org_message("q", "ask-tpm", ["t-rjfm", "tpm/ai"], "t-rjfm", 10),
    ];
    let board = board(organization(false), recent, vec![]);
    let turns: Vec<(&str, Answerer, Option<&str>, Option<&str>)> = flow_of(&board)
        .tasks
        .iter()
        .flat_map(|task| &task.turns)
        .map(|t| {
            (
                t.id.as_str(),
                t.answerer,
                t.from_id.as_deref(),
                t.to_id.as_deref(),
            )
        })
        .collect();
    assert!(
        turns.contains(&("u", Answerer::Director, Some("tpm-ai"), Some("director"))),
        "{turns:?}"
    );
    assert!(
        turns.contains(&("i", Answerer::Tpm, Some("director"), Some("tpm-web"))),
        "{turns:?}"
    );
    assert!(
        turns.contains(&("q", Answerer::Tpm, Some("swe"), Some("tpm-ai"))),
        "{turns:?}"
    );
    // instruct を Director の番に数えない。
    let director = turns.iter().filter(|t| t.1 == Answerer::Director).count();
    assert_eq!(director, 1, "{turns:?}");
}

fn answered(message: Message, to: &str) -> Message {
    Message {
        reply_to: Some(to.to_owned()),
        ..message
    }
}

#[test]
fn 組織の_instruct_と_ask_director_は_返事で閉じ_director_の行に入る() {
    let recent = vec![
        answered(
            org_message(
                "n",
                "director-notify",
                ["director", "tpm/ai"],
                "director",
                40,
            ),
            "u",
        ),
        answered(
            team_tpm_message("r", "report-director", ["tpm/web-capture", "director"], 30),
            "i",
        ),
        team_tpm_message("u", "ask-director", ["tpm/ai", "director"], 20),
        org_message(
            "i",
            "instruct",
            ["director", "tpm/web-capture"],
            "director",
            10,
        ),
    ];
    let board = board(organization(false), recent, vec![]);
    let tasks = &flow_of(&board).tasks;
    // 班の TPM の Key の無い記録も、送り手で Director の行（director）に入る。tpm の行は作らない。
    let keys: Vec<&str> = tasks.iter().map(|task| task.key.as_str()).collect();
    assert_eq!(keys, ["director"], "{keys:?}");
    // 返事が来たので、答える番は残らない。
    let turns: Vec<&str> = tasks
        .iter()
        .flat_map(|task| &task.turns)
        .map(|turn| turn.id.as_str())
        .collect();
    assert!(turns.is_empty(), "{turns:?}");
}

#[test]
fn 組織でない_project_では_ラベル_tpm_boss_が在っても_上は今までどおり() {
    // roster #697 の後に起こした、組織でない project のメンバー（TPM と Auditor の boss は ceo）。
    let labelled = |id: &str, role: &str, key: Option<&str>, boss: &str, received: i64| {
        let mut row = placed(id, role, key, "/w/garden", received);
        row.labels.insert("tpm.boss".to_owned(), boss.to_owned());
        row
    };
    let rows = vec![
        labelled("lead", "tpm", None, "ceo", 1),
        labelled("maker", "software-engineer", Some("T-1"), "tpm", 2),
        labelled("reader", "staff-engineer", Some("T-1.staff"), "tpm", 3),
        labelled("audit", "auditor", Some("audit"), "ceo", 4),
    ];
    assert_eq!(
        ranks_of(rows),
        [
            rank("lead", None, None),
            rank("maker", Some("lead"), None),
            rank("reader", Some("maker"), None),
            // Auditor は、組織の無い所では今までどおり TPM の下（CEO の横にしない）。
            rank("audit", Some("lead"), None),
        ]
    );
}

#[test]
fn 前の版の行で_設定の_project_に_tpm_が_2_人居ても_どちらも_director() {
    let mut rows = company();
    rows.push(placed("boss2", "tpm", None, "/w/hq", 7));
    // 前の版の行の TPM にも roster start が boss ceo を書く。ラベルが在っても Director の下から外れない。
    for row in rows.iter_mut().filter(|row| row.id == "lead") {
        row.labels.insert("tpm.boss".to_owned(), "ceo".to_owned());
    }
    let board = build(Source {
        org: Org {
            director: Some("/w/hq".to_owned()),
        },
        ..source(rows, Vec::new(), Vec::new())
    });
    let members = members_of(&board);
    let of = |id: &str| members.iter().find(|m| m.id == id).unwrap();
    for id in ["boss", "boss2"] {
        assert_eq!(of(id).tier, Some(Tier::Director), "{id}");
        assert_eq!(of(id).lead, None, "{id}");
    }
    assert!(of("lead").lead.is_some());
}

#[test]
fn 前の記録の宛先_tpm_の頼みも_役_director_の者に結ぶ() {
    let mut rows = organization(false);
    // 前の記録: 班の TPM が、宛先 tpm・宛先の project が Director の project で頼んだ。
    let old = Message {
        project: "-w-ai".to_owned(),
        to_project: Some("-w-engineering".to_owned()),
        ..message("o", "ask-other-tpm", "tpm", "tpm", 10)
    };
    // 前の記録の project の名で引けるよう、班の TPM の宛先を tpm にする（前の版の行）。
    rows[2].labels.remove("tpm.key");
    let board = board(rows, vec![old], vec![]);
    let hop = &flow_of(&board).recent[0];
    assert_eq!(hop.to_id.as_deref(), Some("director"));
}

#[test]
fn 許し待ちの頭を読み_頭を外した残りを返す() {
    // roster の HEAVY_WAIT の字のまま（t-9eh8）。返事待ちは「回答待ち(TPM): 」の後に付く。
    assert_eq!(
        permit_wait(
            "回答待ち(TPM): 許し待ち（返事待ち）: wasm の build。CEO の手: 要りません（判じるのは DevOps）"
        ),
        Some((
            Permit::Asked,
            "wasm の build。CEO の手: 要りません（判じるのは DevOps）"
        ))
    );
    assert_eq!(
        permit_wait("許し待ち（順番待ち）: e2e。2026-12-25T23:06:37Z の後に頼み直す。"),
        Some((Permit::Queue, "e2e。2026-12-25T23:06:37Z の後に頼み直す。"))
    );
    assert_eq!(
        permit_wait("  許し待ち（環境が混んでいる）: build "),
        Some((Permit::Load, "build"))
    );
    // 頭の無い字・前の字・ほかの待ちは、許し待ちでない。
    for text in [
        "回答待ち(TPM): 次の依頼",
        "回答待ち(TPM): 重い試しの許し",
        "作業中: 許し待ち（順番待ち）: e2e",
        "許し待ち: e2e",
        "",
    ] {
        assert_eq!(permit_wait(text), None, "{text}");
    }
}

#[test]
fn 割り当て待ちの頭も_許し待ちと同じ種類で読む() {
    // roster は「許しの枠」を「CPU の割り当て」に言い替え、頭も「割り当て待ち（…）」にする（roster の local-8）。
    // 前の頭「許し待ち（…）」も読み続ける（上の試験）。
    assert_eq!(
        permit_wait(
            "回答待ち(TPM): 割り当て待ち（返事待ち）: wasm の build。CEO の手: 要りません（判じるのは DevOps）"
        ),
        Some((
            Permit::Asked,
            "wasm の build。CEO の手: 要りません（判じるのは DevOps）"
        ))
    );
    assert_eq!(
        permit_wait("割り当て待ち（順番待ち）: e2e。2026-12-25T23:06:37Z の後に頼み直す。"),
        Some((Permit::Queue, "e2e。2026-12-25T23:06:37Z の後に頼み直す。"))
    );
    assert_eq!(
        permit_wait("  割り当て待ち（環境が混んでいる）: build "),
        Some((Permit::Load, "build"))
    );
    for text in [
        "作業中: 割り当て待ち（順番待ち）: e2e",
        "割り当て待ち: e2e",
        "割り当て待ち（順番待ち）e2e",
    ] {
        assert_eq!(permit_wait(text), None, "{text}");
    }
}

#[test]
fn ci_の_run_と照らす名は_課題の_key_を先に_外へ書く名は先に来たメンバーの課題に結ぶ() {
    let with = |row: Row, external: &str| Row {
        external_key: Some(external.to_owned()),
        ..row
    };
    let here = [
        // 後から来た、同じ外へ書く名のメンバー（子の課題など）。
        quiet(with(
            row("b", "software-engineer", Some("local-2"), 200),
            "EXAMPLE-1",
        )),
        quiet(with(
            row("a", "software-engineer", Some("local-1"), 100),
            "EXAMPLE-1",
        )),
        quiet(row("c", "software-engineer", Some("local-3"), 300)),
        // 課題をまたぐ役割は結ばない。
        quiet(with(row("t", "tpm", None, 50), "example/repo#1")),
    ];
    let pair = |name: &str, task: &str| (name.to_owned(), task.to_owned());
    assert_eq!(
        tasks_of(&here),
        [
            pair("local-1", "local-1"),
            pair("local-2", "local-2"),
            pair("local-3", "local-3"),
            pair("EXAMPLE-1", "local-1"),
            pair("EXAMPLE-1", "local-2"),
        ]
    );
}

#[test]
fn 台座の_merge_は_長さの内の_merged_だけを_60_件で切らずに新しい順に渡す() {
    const HOUR: i64 = 60 * 60 * 1000;
    let now = 100 * HOUR;
    let work = |n: usize, kind: &str, ago: i64| Work {
        id: format!("w{n}"),
        kind: kind.to_owned(),
        at: now - ago,
        ..Work::default()
    };
    // 新しい方の 70 件は review（recent の 60 件を埋める）。merge はその後ろの 2 時間前と、長さの外の 7 時間前。
    let mut all: Vec<Work> = (0..70).map(|n| work(n, "review", 10)).collect();
    all.push(work(70, "merged", 2 * HOUR));
    all.push(work(71, "merged", HOUR));
    all.push(work(72, "merged", 7 * HOUR));
    all.push(work(73, "done", HOUR));
    let board = build(Source {
        work: Section::Ready((all, false)),
        now,
        merges_since: now - 6 * HOUR,
        ..source(Vec::new(), Vec::new(), Vec::new())
    });
    let done = board.work.ready().unwrap();
    assert_eq!(done.recent.len(), 60);
    assert!(done.recent.iter().all(|w| w.kind == "review"));
    let ids: Vec<&str> = done.merges.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["w71", "w70"]);
    assert_eq!(done.merged, 3);
}
