//! 盤面の計算（[`lightboard_core::board`]）: 宛先の名と、今居るメンバーの結び・返事待ち・片付いた物の数。data は作り物。
use std::collections::HashMap;

use lightboard_core::board::{Board, Flow, Member, Messages, Shelf, Source, Work, build};
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::lanes::Row;
use lightboard_core::messages::{Message, WAITING};
use lightboard_core::section::Section;
use lightboard_core::tasks::{Left, Status, Waiting};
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
        sessions: Section::Ready(rows),
        calls: Some(HashMap::from([("maker".to_owned(), 7)])),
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
    assert_eq!((of("maker").calls, of("reader").calls), (Some(7), Some(0)));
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
        calls: None,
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
        calls: None,
        messages: Section::Failed(Text::new("upstream-slow")),
        since: None,
        left: Left::default(),
        pages: Section::Failed(Text::new("upstream-slow")),
        ci: None,
        work: Section::Ready((all, false)),
    });
    let done = board.work.ready().unwrap();
    assert_eq!((done.merged, done.done), (2, 0));
    assert_eq!((done.reviews, done.incidents), (1, 1));
    let ids: Vec<&str> = done.recent.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["d", "c", "a"]);
}
