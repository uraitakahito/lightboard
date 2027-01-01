//! 筋と軸への置き方。callboard の試験を写した物。
use lightboard_core::graph::lanes::{
    Costs, Edge, Place, Placed, Row, Span, Spend, build, events_from, from_name, tick_step, ticks,
};
use lightboard_core::graph::presence::Presence::{In, Lost, Out};
use lightboard_core::graph::{self, Cost, Source, ci, window_of};
use lightboard_core::org::Org;
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::text::Text;

/// 2026-12-03T00:00:00Z（日本の時刻の 09:00）。
const T0: i64 = 1_796_256_000_000;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

const ROLE: &str = "tpm.role";
const SUBJECT: &str = "tpm.subject";
const KEY: &str = "tpm.key";

/// T0 から 1 時間、稼働したセッション。
fn row(id: &str, name: &str, labels: &[(&str, &str)]) -> Row {
    Row {
        id: id.to_owned(),
        name: name.to_owned(),
        kind: "ai".to_owned(),
        labels: labels
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        received: T0,
        entered: Some(T0),
        exited: Some(T0 + HOUR),
        ..Row::default()
    }
}

/// 稼働中のセッション。
fn running(row: Row) -> Row {
    Row {
        present: true,
        exited: None,
        ..row
    }
}

fn human(id: &str) -> Row {
    Row {
        kind: "human".to_owned(),
        entered: None,
        exited: None,
        received: T0 - 30 * DAY,
        ..row(id, "person.1", &[])
    }
}

fn edge(id: &str, kind: &str, from: &str, to: &str) -> Edge {
    Edge {
        id: id.to_owned(),
        kind: kind.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
    }
}

fn window(from: i64, to: i64) -> Window {
    Window { from, to }
}

fn free() -> Section<Costs> {
    Section::Ready(Costs::new(window(T0, T0), []))
}

/// 今（`now`）までの期間に置く。
fn place(rows: &[Row], from: i64, now: i64) -> Placed {
    build(rows, &[], window(from, now), now, free())
}

fn lane(key: &str) -> Place {
    Place::Lane(key.to_owned())
}

fn span(start: i64, end: i64) -> Span {
    Span {
        start,
        end,
        open: false,
        inferred: false,
    }
}

fn ids(placed: &Placed) -> Vec<&str> {
    placed.sessions.iter().map(|s| s.id.as_str()).collect()
}

#[test]
fn 名の決まりから_key_と役割を取る() {
    for (name, key, role) in [
        ("app-12-swe.1", Some("app-12"), "software-engineer"),
        ("t-a1b2-staff.1", Some("t-a1b2"), "staff-engineer"),
        ("app-tpm.13", Some("app"), "tpm"),
        ("ops-devops.29", Some("ops"), "devops-engineer"),
        ("tpm.1", None, "tpm"),
    ] {
        assert_eq!(from_name(name), (key, Some(role)), "{name}");
    }
    for name in ["se.1", "person.1", "app-12-swe", "app-12-swe.x", "x", ""] {
        assert_eq!(from_name(name), (None, None), "{name}");
    }
}

#[test]
fn 課題の_key_は_subject_を_key_より先に_ラベルを名より先に取る() {
    let labels = [
        (SUBJECT, "t-a1b2"),
        (KEY, "t-a1b2.staff"),
        (ROLE, "staff-engineer"),
    ];
    for (name, labels, key) in [
        ("t-a1b2-staff.1", &labels[..], "t-a1b2"),
        ("app-12-swe.1", &[(KEY, "APP-12")], "APP-12"),
        ("app-12-swe.1", &[], "app-12"),
        ("se.1", &[(KEY, "t-c3d4")], "t-c3d4"),
        // 空のラベルは、無いのと同じ。
        ("app-12-swe.1", &[(KEY, "")], "app-12"),
    ] {
        assert_eq!(row("s", name, labels).place(), lane(key), "{labels:?}");
    }
}

#[test]
fn subject_が無ければ_メンバーの_key_の印を落として_課題の筋() {
    let staff = [(KEY, "t-a1b2.staff"), (ROLE, "staff-engineer")];
    assert_eq!(row("s", "t-a1b2-staff.1", &staff).place(), lane("t-a1b2"));
    // 印でない点（大文字を含む）は落とさない。
    assert_eq!(row("x", "x.1", &[(KEY, "A.B")]).place(), lane("A.B"));
}

#[test]
fn 人と_課題をまたぐセッションは軸_課題も役割も分からなければ_置かない() {
    assert_eq!(human("h").place(), Place::Axis);
    for (name, labels) in [
        ("app-tpm.13", &[(ROLE, "tpm")][..]),
        (
            "ops-devops.26",
            &[(KEY, "ops"), (ROLE, "devops-engineer")][..],
        ),
        ("audit.1", &[(ROLE, "auditor")]),
        ("engineering-editor.1", &[(ROLE, "managing-editor")]),
        // 役割のラベルが無ければ、名の決まりで。
        ("tpm.1", &[(KEY, "t-c3d4")]),
        ("ops-devops.29", &[]),
        ("engineering-editor.2", &[]),
    ] {
        assert_eq!(row("x", name, labels).place(), Place::Axis, "{name}");
    }
    assert_eq!(row("x", "se.1", &[]).place(), Place::Unplaced);
}

#[test]
fn 筋の始めと終わりは_最初の登場と最後の退場_稼働中なら今() {
    let now = T0 + 10 * HOUR;
    let swe = Row {
        entered: Some(T0 + HOUR),
        exited: Some(T0 + 3 * HOUR),
        ..row("a", "app-12-swe.1", &[(KEY, "APP-12")])
    };
    let staff = Row {
        entered: Some(T0 + 2 * HOUR),
        exited: Some(T0 + 4 * HOUR),
        ..row("b", "app-12-staff.1", &[(SUBJECT, "APP-12")])
    };
    let placed = place(&[swe.clone(), staff.clone()], T0, now);
    let lane = &placed.lanes[0];
    assert_eq!(lane.key, "APP-12");
    assert_eq!((lane.start, lane.end), (T0 + HOUR, T0 + 4 * HOUR));
    assert!(!lane.live);
    assert_eq!(lane.sessions, ["a", "b"]);
    let placed = place(&[swe, running(staff)], T0, now);
    assert_eq!(placed.lanes[0].end, now);
    assert!(placed.lanes[0].live);
    assert_eq!(placed.sessions[1].end, now);
}

#[test]
fn 登場の記録が無ければ登録から_退場の記録も無ければ_そこで終わる() {
    let bare = Row {
        entered: None,
        exited: None,
        received: T0 + 5 * MINUTE,
        ..row("a", "app-12-swe.1", &[])
    };
    let placed = place(&[bare], T0, T0 + DAY);
    let session = &placed.sessions[0];
    assert_eq!(
        (session.start, session.end),
        (T0 + 5 * MINUTE, T0 + 5 * MINUTE)
    );
}

#[test]
fn 時ごとの額は_セッションごとに_行の終わりの時刻の時へ足し_時の順に() {
    let rows = [
        ("a", T0 + 3 * HOUR + 1, 30),
        ("a", T0 + HOUR + 10, 10),
        ("a", T0 + 2 * HOUR - 1, 5),
        // 時の境ちょうどの行は、次の時。
        ("a", T0 + 2 * HOUR, 7),
        ("b", T0 + HOUR, 4),
    ];
    let rows = rows.map(|(id, at, cost)| (id.to_owned(), at, cost));
    let costs = Costs::new(window(T0, T0 + DAY), rows);
    let of = |id: &str| -> Vec<(i64, i64)> {
        let hours = costs.hours[id].iter();
        hours.map(|s| ((s.at - T0) / HOUR, s.cost)).collect()
    };
    assert_eq!(of("a"), [(1, 15), (2, 7), (3, 30)]);
    assert_eq!(of("b"), [(1, 4)]);
    assert_eq!(costs.hours.len(), 2);
}

#[test]
fn 額は_セッションと筋と計に載せ_置かなかったセッションの額は入れない() {
    let now = T0 + 10 * HOUR;
    let rows = [
        row("a", "app-12-swe.1", &[(KEY, "APP-12")]),
        row("b", "app-12-staff.1", &[(SUBJECT, "APP-12")]),
        row("t", "app-tpm.13", &[(ROLE, "tpm")]),
        row("x", "se.1", &[]),
    ];
    let spent = [
        ("a", T0, 1_000_000),
        ("a", T0 + 2 * HOUR, 250_000),
        ("t", T0 + HOUR, 40_000_000),
        ("x", T0, 9_000_000),
    ];
    let spent = spent.map(|(id, at, cost)| (id.to_owned(), at, cost));
    let asked = window(T0, now);
    let costs = Section::Ready(Costs::new(asked, spent));
    let placed = build(&rows, &[], asked, now, costs);
    let costs: Vec<_> = placed.sessions.iter().map(|s| (&*s.id, s.cost)).collect();
    assert_eq!(costs, [("a", 1_250_000), ("b", 0), ("t", 40_000_000)]);
    let hour = |at, cost| Spend { at, cost };
    assert_eq!(
        placed.sessions[0].spend,
        [hour(T0, 1_000_000), hour(T0 + 2 * HOUR, 250_000)]
    );
    assert!(placed.sessions[1].spend.is_empty());
    assert!(placed.sessions[2].on_axis());
    assert_eq!(placed.lanes[0].cost, 1_250_000);
    let total = Cost {
        window: asked,
        total: 41_250_000,
    };
    assert_eq!(placed.cost, Section::Ready(total));
}

#[test]
fn 額を読めなければ_額は_0_で_訳を載せる() {
    let now = T0 + 10 * HOUR;
    let why = Section::Failed(Text::plain("why"));
    let rows = [row("a", "app-12-swe.1", &[(KEY, "APP-12")])];
    let placed = build(&rows, &[], window(T0, now), now, why);
    assert_eq!(placed.sessions[0].cost, 0);
    assert!(placed.sessions[0].spend.is_empty());
    assert_eq!(placed.lanes[0].cost, 0);
    assert_eq!(placed.cost, Section::Failed(Text::plain("why")));
}

#[test]
fn 筋は始めの順_同じなら_key_の字の順() {
    let at = |id: &str, name: &str, hours: i64| Row {
        entered: Some(T0 + hours * HOUR),
        exited: None,
        ..row(id, name, &[])
    };
    let rows = [
        at("a", "t-b-swe.1", 2),
        at("b", "t-c-swe.1", 1),
        at("c", "t-a-swe.1", 1),
    ];
    let placed = place(&rows, T0, T0 + DAY);
    let keys: Vec<_> = placed.lanes.iter().map(|l| l.key.as_str()).collect();
    assert_eq!(keys, ["t-a", "t-c", "t-b"]);
}

#[test]
fn 線は_両端を置いた物だけ() {
    let now = T0 + DAY;
    let rows = [
        running(row("t", "app-tpm.13", &[(ROLE, "tpm")])),
        row("a", "app-12-swe.1", &[(KEY, "APP-12")]),
        row("n", "app-12-swe.2", &[(KEY, "APP-12")]),
        row("x", "se.1", &[]),
    ];
    let edges = [
        edge("l1", "launched", "t", "a"),
        edge("l2", "continued", "a", "n"),
        edge("l3", "launched", "t", "gone"),
        edge("l4", "launched", "t", "x"),
    ];
    let placed = build(&rows, &edges, window(T0, now), now, free());
    assert_eq!(placed.edges, edges[..2]);
    assert_eq!(placed.unplaced, 1);
    assert_eq!(ids(&placed), ["t", "a", "n"]);
    let tpm = &placed.sessions[0];
    assert_eq!((&tpm.lane, tpm.role.as_deref()), (&None, Some("tpm")));
    assert_eq!(placed.sessions[1].lane.as_deref(), Some("APP-12"));
    assert_eq!(placed.lanes.len(), 1);
}

#[test]
fn 空の答え() {
    let now = T0 + DAY;
    let answer = graph::build(Source {
        window: window(T0, now),
        now,
        as_of: now - 1,
        rows: Vec::new(),
        edges: Vec::new(),
        truncated: true,
        costs: free(),
        ci: None,
        org: Default::default(),
    });
    assert!(answer.lanes.is_empty() && answer.sessions.is_empty() && answer.edges.is_empty());
    assert_eq!((answer.unplaced, answer.truncated), (0, true));
    assert_eq!((answer.window, answer.now), (window(T0, now), now));
    assert_eq!((answer.as_of, answer.ci), (now - 1, None));
    assert_eq!((answer.step, answer.ticks.len()), (3 * HOUR, 9));
}

#[test]
fn 目盛りの間は_期間の長さで替わる() {
    for (span, step) in [
        (HOUR, 15 * MINUTE),
        (2 * HOUR, 15 * MINUTE),
        (2 * HOUR + 1, 3 * HOUR),
        (2 * DAY, 3 * HOUR),
        (2 * DAY + 1, DAY),
        (14 * DAY, DAY),
        (14 * DAY + 1, 7 * DAY),
    ] {
        assert_eq!(tick_step(window(T0, T0 + span)), step, "{span}");
    }
}

#[test]
fn 目盛りは_日本の時刻の切りのよい所で_両端を含む() {
    let got = ticks(window(T0, T0 + DAY));
    assert_eq!(got.len(), 9);
    assert_eq!((got[0], got[8]), (T0, T0 + DAY));
    // 日本の時刻の 09:10 からなら、12:00 から。
    assert_eq!(ticks(window(T0 + 10 * MINUTE, T0 + DAY))[0], T0 + 3 * HOUR);
    // 1 日ごとの目盛りは、日本の時刻の 0 時（UTC の 15 時）。
    let got = ticks(window(T0, T0 + 7 * DAY));
    assert_eq!((got.len(), got[0]), (7, T0 + 15 * HOUR));
}

#[test]
fn 筋は_key_の大小をそろえてまとめ_見せる字はラベルの物() {
    let old = row("o", "app-12-swe.1", &[]);
    let new = row("n", "app-12-swe.2", &[(KEY, "APP-12")]);
    let placed = place(&[old, new], T0, T0 + DAY);
    assert_eq!(placed.lanes.len(), 1);
    assert_eq!(placed.lanes[0].key, "APP-12");
    assert_eq!(placed.lanes[0].sessions, ["o", "n"]);
    let on = |i: usize| placed.sessions[i].lane.as_deref();
    assert_eq!((on(0), on(1)), (Some("APP-12"), Some("APP-12")));
}

#[test]
fn 過去の期間では_稼働中のセッションも光らず_終わりは期間の終わり() {
    let now = T0 + 30 * DAY;
    let rows = [running(row("a", "app-12-swe.1", &[(KEY, "APP-12")]))];
    let past = build(&rows, &[], window(T0, T0 + DAY), now, free());
    let session = &past.sessions[0];
    assert_eq!(
        (session.live, session.present, session.end),
        (false, true, T0 + DAY)
    );
    assert_eq!((past.lanes[0].live, past.lanes[0].end), (false, T0 + DAY));
    let current = place(&rows, now - DAY, now);
    let session = &current.sessions[0];
    assert_eq!((session.live, session.end), (true, now));
    assert!(current.lanes[0].live);
}

#[test]
fn 稼働した間が期間に掛からなければ落とす_先の期間の稼働中のセッションも() {
    let now = T0 + DAY;
    let later = Row {
        entered: Some(T0 + 4 * DAY),
        ..row("l", "app-13-swe.1", &[(KEY, "APP-13")])
    };
    let rows = [running(row("r", "app-12-swe.1", &[(KEY, "APP-12")])), later];
    let ahead = build(&rows, &[], window(now + DAY, now + 2 * DAY), now, free());
    assert!(ahead.sessions.is_empty() && ahead.lanes.is_empty());
    assert_eq!(ids(&place(&rows, T0, now)), ["r"]);
}

#[test]
fn 人は_出すセッションと線で結ばれた時だけ出す() {
    let now = T0 + DAY;
    let rows = [
        running(row("t", "app-tpm.13", &[(ROLE, "tpm")])),
        human("h"),
        human("stranger"),
    ];
    let edges = [edge("l1", "launched", "h", "t")];
    let placed = build(&rows, &edges, window(T0, now), now, free());
    assert_eq!(ids(&placed), ["t", "h"]);
    assert_eq!(placed.edges.len(), 1);
    // 先の期間では、結ばれた相手が落ちるので、人も落ちる。
    let ahead = window(now + DAY, now + 2 * DAY);
    let placed = build(&rows, &edges, ahead, now, free());
    assert!(placed.sessions.is_empty());
}

#[test]
fn 帯は_停止と再入で_2_本_稼働中の物は今まで() {
    let now = T0 + 10 * HOUR;
    let back = Row {
        present: true,
        exited: Some(T0 + 2 * HOUR),
        presence: vec![(T0, In), (T0 + 2 * HOUR, Out), (T0 + 5 * HOUR, In)],
        ..row("a", "app-12-swe.1", &[(KEY, "APP-12")])
    };
    let open = Span {
        open: true,
        ..span(T0 + 5 * HOUR, now)
    };
    assert_eq!(
        place(&[back], T0 - HOUR, now).sessions[0].spans,
        [span(T0, T0 + 2 * HOUR), open]
    );
    // 出来事は居るままでも、今は止まっているのなら、最後の退場まで。
    let stopped = Row {
        exited: Some(T0 + 3 * HOUR),
        presence: vec![(T0, In)],
        ..row("b", "app-12-swe.2", &[(KEY, "APP-12")])
    };
    assert_eq!(
        place(&[stopped], T0 - HOUR, now).sessions[0].spans,
        [span(T0, T0 + 3 * HOUR)]
    );
}

#[test]
fn 推しの幕引きで終わった帯には_印を付ける() {
    let now = T0 + 10 * HOUR;
    let lost = Row {
        inferred: true,
        presence: vec![(T0, In), (T0 + HOUR, Lost)],
        ..row("a", "app-12-swe.1", &[(KEY, "APP-12")])
    };
    let inferred = Span {
        inferred: true,
        ..span(T0, T0 + HOUR)
    };
    assert_eq!(place(&[lost], T0 - HOUR, now).sessions[0].spans, [inferred]);
}

#[test]
fn 帯は期間で切り_外の物は落とす() {
    let at = |hours: i64| T0 + hours * HOUR;
    let row = Row {
        exited: Some(at(6)),
        presence: vec![
            (at(0), In),
            (at(1), Out),
            (at(2), In),
            (at(4), Out),
            (at(5), In),
            (at(6), Out),
        ],
        ..row("a", "app-12-swe.1", &[(KEY, "APP-12")])
    };
    let end = at(5) + 30 * MINUTE;
    let placed = build(&[row], &[], window(at(3), end), T0 + DAY, free());
    assert_eq!(
        placed.sessions[0].spans,
        [span(at(3), at(4)), span(at(5), end)]
    );
}

#[test]
fn 出来事の無いセッションの帯は_1_本_軸のセッションは帯を持たない() {
    let now = T0 + DAY;
    let rows = [
        row("a", "app-12-swe.1", &[(KEY, "APP-12")]),
        running(row("b", "app-12-staff.1", &[(KEY, "APP-12")])),
        Row {
            presence: vec![(T0, In)],
            ..row("t", "app-tpm.13", &[(ROLE, "tpm")])
        },
    ];
    let placed = place(&rows, T0 - HOUR, now);
    let open = Span {
        open: true,
        ..span(T0, now)
    };
    let spans = |i: usize| &placed.sessions[i].spans[..];
    assert_eq!(spans(0), [span(T0, T0 + HOUR)]);
    assert_eq!(spans(1), [open]);
    assert!(placed.sessions[2].on_axis() && spans(2).is_empty());
}

#[test]
fn 線と出来事は_筋のいちばん古い登録から引く_期間の_7_日前まで() {
    let at = |name: &str, received: i64| Row {
        received,
        ..row("a", name, &[])
    };
    let from = |rows: &[Row]| events_from(rows, T0) - T0;
    assert_eq!(from(&[]), 0);
    // 期間の中の登録なら、期間の始めから。
    assert_eq!(from(&[at("app-12-swe.1", T0 + HOUR)]), 0);
    let older = at("app-12-swe.1", T0 - 3 * DAY);
    assert_eq!(from(&[at("app-12-swe.2", T0), older.clone()]), -3 * DAY);
    assert_eq!(from(&[at("app-12-swe.1", T0 - 30 * DAY)]), -7 * DAY);
    // 軸のセッションは数えない。
    assert_eq!(from(&[older, at("tpm.1", T0 - 5 * DAY)]), -3 * DAY);
}

#[test]
fn 期間は_書かなければ直近_1_日_片方だけなら_もう片方を補う() {
    let now = T0 + 10 * DAY;
    let of = |from: Option<i64>, to: Option<i64>| {
        let window = graph::window(from, to, now)?;
        Some(((window.from - T0) / DAY, (window.to - T0) / DAY))
    };
    assert_eq!(of(None, None), Some((9, 10)));
    assert_eq!(of(None, Some(T0 + 3 * DAY)), Some((2, 3)));
    assert_eq!(of(Some(T0), None), Some((0, 10)));
    // 今までが 1 日に満たない始めと、先の始め。
    assert_eq!(of(Some(now), None), Some((10, 11)));
    assert_eq!(of(Some(T0 + 20 * DAY), None), Some((20, 21)));
    assert_eq!(of(Some(T0), Some(T0 + DAY)), Some((0, 1)));
    assert_eq!(of(Some(T0 + DAY), Some(T0)), None);
    assert_eq!(of(Some(T0), Some(T0)), None);
}

#[test]
fn セッションから決める期間は_稼働した間を_1_日から_7_日にした物() {
    let now = T0 + 10 * DAY;
    let of = |start: i64, end: Option<i64>| {
        let window = window_of(T0 + start * HOUR, end.map(|end| T0 + end * HOUR), now);
        ((window.from - T0) / HOUR, (window.to - T0) / HOUR)
    };
    // 稼働中: 今まで。長ければ 7 日。
    assert_eq!(of(8 * 24, None), (8 * 24, 10 * 24));
    assert_eq!(of(0, None), (3 * 24, 10 * 24));
    // 短く居た物は、終わりから 1 日前まで広げる。
    assert_eq!(of(97, Some(100)), (76, 100));
    // 先の時刻の退場は、今で止める。
    assert_eq!(of(8 * 24, Some(20 * 24)), (8 * 24, 10 * 24));
}

/// 組織の段の設定 `director` で組んだ時系列の、Director の印の付いたセッションの id。
fn directors(rows: Vec<Row>, director: Option<&str>) -> Vec<String> {
    let now = T0 + DAY;
    let answer = graph::build(Source {
        window: window(T0, now),
        now,
        as_of: now - 1,
        rows,
        edges: Vec::new(),
        truncated: false,
        costs: free(),
        ci: None,
        org: Org {
            director: director.map(str::to_owned),
        },
    });
    let marked = answer.sessions.iter().filter(|s| s.director);
    marked.map(|s| s.id.clone()).collect()
}

#[test]
fn 組織の段の設定が在れば_上に立つ_project_の_tpm_の席にだけ_director_の印を付ける() {
    let rows = || {
        vec![
            row(
                "boss",
                "hq-tpm.1",
                &[("tpm.role", "tpm"), ("tpm.project", "/w/hq")],
            ),
            row(
                "shared",
                "devops.1",
                &[("tpm.role", "devops-engineer"), ("tpm.project", "/w/hq")],
            ),
            row(
                "lead",
                "garden-tpm.1",
                &[("tpm.role", "tpm"), ("tpm.project", "/w/garden")],
            ),
        ]
    };
    assert_eq!(directors(rows(), Some("hq")), ["boss"]);
    assert!(directors(rows(), None).is_empty());
    assert!(directors(rows(), Some("nowhere")).is_empty());
    // 名が 2 つの project に合えば、どちらにも付けない。
    let mut two = rows();
    two.push(row(
        "boss2",
        "hq-tpm.1",
        &[("tpm.role", "tpm"), ("tpm.project", "/v/hq")],
    ));
    assert!(directors(two, Some("hq")).is_empty());
}

#[test]
fn 時系列の_director_は今居るセッションの_folder_から決め_末の_スラッシュは見ない() {
    let tpm = |id: &str, folder: &str| {
        row(
            id,
            &format!("{id}.1"),
            &[("tpm.role", "tpm"), ("tpm.project", folder)],
        )
    };
    // 前に居た別の folder の TPM（名の最後の段が同じ）が期間に居ても、今居る方で決める。
    let rows = vec![running(tpm("boss", "/w/hq")), tpm("old", "/v/hq")];
    assert_eq!(directors(rows, Some("hq")), ["boss"]);
    // 誰も今居なければ、期間の中のみなから決める（2 つに合えば付けない）。
    let rows = vec![tpm("boss", "/w/hq"), tpm("old", "/v/hq")];
    assert!(directors(rows, Some("hq")).is_empty());
    // 同じ folder の末の / の有る無しは、同じ物。
    let rows = vec![
        running(tpm("boss", "/w/hq")),
        running(tpm("next", "/w/hq/")),
    ];
    assert_eq!(directors(rows, Some("hq")), ["boss", "next"]);
}

/// `branches` の PR の run（10 分から 20 分まで動いて通った物）だけの CI の記録。
fn ci_source(branches: &[&str]) -> ci::Source {
    let run = |(n, branch): (i64, &&str)| ci::Run {
        repo: "example/repo".to_owned(),
        run: n + 1,
        attempt: 1,
        workflow: ".github/workflows/ci.yml".to_owned(),
        event: "pull_request".to_owned(),
        branch: Some((*branch).to_owned()),
        status: "completed".to_owned(),
        conclusion: Some("success".to_owned()),
        started: T0 + 10 * MINUTE,
        ended: Some(T0 + 20 * MINUTE),
        jobs_known: true,
        seen: T0 + 20 * MINUTE,
        running: vec![(T0 + 10 * MINUTE, Some(T0 + 20 * MINUTE))],
        ..ci::Run::default()
    };
    ci::Source {
        state: ci::State::Running,
        state_since: Some(T0),
        resumes: None,
        repos: vec![ci::Repo {
            name: "example/repo".to_owned(),
            until: Some(T0 + HOUR),
            since: Some(T0 - HOUR),
            failures: 0,
        }],
        runs: (0..).zip(branches).map(run).collect(),
        truncated: false,
    }
}

#[test]
fn ci_の_run_は_筋のセッションの外へ書く名でも筋に結び_同じ名なら先に始まった筋に結ぶ() {
    let now = T0 + DAY;
    let with = |row: Row, external: &str| Row {
        external_key: Some(external.to_owned()),
        ..row
    };
    let swe = |id: &str, key: &str| row(id, "se.1", &[(ROLE, "software-engineer"), (KEY, key)]);
    let later = Row {
        entered: Some(T0 + 30 * MINUTE),
        ..swe("b", "local-2")
    };
    let rows = vec![
        with(swe("a", "local-1"), "EXAMPLE-1"),
        // 同じ外へ書く名を持つ、後から始まった筋（子の課題など）。
        with(later, "EXAMPLE-1"),
        with(swe("c", "local-3"), "example/repo#1"),
    ];
    let answer = graph::build(Source {
        window: window(T0, now),
        now,
        as_of: now - 1,
        rows,
        edges: Vec::new(),
        truncated: false,
        costs: free(),
        ci: Some(Section::Ready(ci_source(&[
            "example-1/impl",
            "local-2/impl",
            "local-3/impl",
            "example-2/impl",
        ]))),
        org: Org::default(),
    });
    let Some(Section::Ready(checks)) = answer.ci else {
        panic!("CI の記録が無い");
    };
    let bound: Vec<(Option<&str>, Option<&str>)> = checks
        .attempts
        .iter()
        .map(|a| (a.key.as_deref(), a.lane.as_deref()))
        .collect();
    assert_eq!(
        bound,
        [
            (Some("example-1"), Some("local-1")),
            (Some("local-2"), Some("local-2")),
            (Some("local-3"), Some("local-3")),
            (Some("example-2"), None),
        ]
    );
}
