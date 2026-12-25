//! 通った道を、記録の道の欄から組む。記録は作り物。
mod common;

use common::note;
use lightboard_core::messages::Message;
use lightboard_core::routes::{Route, build};

/// 道に入れた記録（`route` は道の id、`by` は入り方）。
fn on(message: Message, route: &str, by: &str) -> Message {
    Message {
        route_id: Some(route.to_owned()),
        cause_by: Some(by.to_owned()),
        ..message
    }
}

/// 段の（送り手 → 受け手・始まりの秒・持った秒）。Product Manager は「PM」。
fn steps(route: &Route) -> Vec<(String, String, i64, Option<i64>)> {
    let name = |end: &lightboard_core::routes::End| {
        if end.pm {
            "PM".to_owned()
        } else {
            end.name.clone()
        }
    };
    let steps = route.steps.iter();
    steps
        .map(|s| {
            (
                name(&s.from),
                name(&s.to),
                s.at / 1000,
                s.held.map(|h| h / 1000),
            )
        })
        .collect()
}

#[test]
fn 道の欄の無い記録と_outside_と_返事の先だけの行は_道にしない() {
    let messages = vec![
        note("b", "brief", "tpm", "K", 10, None),
        on(note("n", "notify", "tpm", "K", 20, None), "x", "outside"),
        // 前の版の行への返事（道の id が無い）。
        Message {
            cause_by: Some("reply".to_owned()),
            ..note("d", "done", "K", "tpm", 30, Some("b"))
        },
    ];
    assert!(build(&messages).is_empty());
}

#[test]
fn 閉じた道は_段を時刻の順に並べ_受け手が持った長さを付ける() {
    let messages = vec![
        on(note("d", "done", "K", "tpm", 70, Some("b")), "b", "reply"),
        on(note("b", "brief", "tpm", "K", 10, None), "b", "opened"),
        on(
            note("q", "ask-review", "K", "K.staff", 30, None),
            "b",
            "picked",
        ),
        on(
            note("r", "review", "K.staff", "K", 50, Some("q")),
            "b",
            "reply",
        ),
    ];
    let routes = build(&messages);
    assert_eq!(routes.len(), 1);
    let route = &routes[0];
    assert_eq!(
        (route.id.as_str(), route.old, route.holder.is_none()),
        ("b", false, true)
    );
    assert_eq!(route.key.as_deref(), Some("K"));
    let s = |a: &str, b: &str, at, held| (a.to_owned(), b.to_owned(), at, held);
    assert_eq!(
        steps(route),
        [
            s("tpm", "K", 10, Some(20)),
            s("K", "K.staff", 30, Some(20)),
            s("K.staff", "K", 50, Some(20)),
            s("K", "tpm", 70, None),
        ]
    );
    assert_eq!(route.last, 70_000);
}

#[test]
fn まだ返っていない最後の頼みは_段にせず_持ち手にする() {
    let messages = vec![
        on(note("b", "brief", "tpm", "K", 10, None), "b", "opened"),
        on(note("q", "ask-tpm", "K", "tpm", 40, None), "b", "picked"),
    ];
    let route = &build(&messages)[0];
    assert_eq!(steps(route).len(), 1);
    let holder = route.holder.as_ref().unwrap();
    assert_eq!((holder.name.as_str(), holder.pm), ("tpm", false));
    assert_eq!(route.last, 40_000);
}

#[test]
fn product_manager_の段は_伝えた時刻から答えた時刻まで_無ければ送った時刻で代えて見立てにする() {
    let ask = |relayed: Option<i64>| Message {
        relayed_at: relayed.map(|s| s * 1000),
        ..on(note("q", "ask-pm", "K", "tpm", 10, None), "q", "opened")
    };
    let answer = |input: Option<i64>| Message {
        pm_input_at: input.map(|s| s * 1000),
        ..on(
            note("a", "answer", "tpm", "K", 100, Some("q")),
            "q",
            "reply",
        )
    };
    let route = &build(&[ask(Some(20)), answer(Some(80))])[0];
    let s = |a: &str, b: &str, at, held| (a.to_owned(), b.to_owned(), at, held);
    assert_eq!(
        steps(route),
        [
            s("K", "tpm", 10, Some(10)),
            s("tpm", "PM", 20, Some(60)),
            s("tpm", "K", 100, None),
        ]
    );
    assert!(!route.steps[1].estimated);
    // 伝えた時刻が無い: ask-pm の送った時刻から、答えた時刻（無ければ answer の送った時刻）まで。
    let route = &build(&[ask(None), answer(None)])[0];
    assert_eq!(steps(route)[1], s("tpm", "PM", 10, Some(90)));
    assert!(route.steps[1].estimated);
    // まだ答えていなければ、持ち手は Product Manager。
    let route = &build(&[ask(Some(20))])[0];
    assert!(route.holder.as_ref().unwrap().pm);
}

#[test]
fn 相手の返事に道の欄が無い_ほかの_project_の段は_返事の先で点線の_1_段にする() {
    let ask = Message {
        to_project: Some("w-orchard".to_owned()),
        ..on(
            note("q", "ask-other-tpm", "tpm", "tpm", 10, None),
            "q",
            "opened",
        )
    };
    // 相手の project の記録（作り直す前の roster が送った。道の欄が無い）。
    let reply = Message {
        project: "w-orchard".to_owned(),
        ..note("r", "notify-other-tpm", "tpm", "tpm", 50, Some("q"))
    };
    let route = &build(&[ask, reply])[0];
    assert!(
        route.holder.is_none(),
        "返事が在るので、まだ返っていない頼みではない"
    );
    assert_eq!(route.steps.len(), 2);
    let end = |end: &lightboard_core::routes::End| (end.project.clone(), end.name.clone());
    let (first, second) = (&route.steps[0], &route.steps[1]);
    assert!(!first.dotted);
    assert_eq!(end(&first.from), ("p".to_owned(), "tpm".to_owned()));
    assert_eq!(end(&first.to), ("w-orchard".to_owned(), "tpm".to_owned()));
    // 点線の段は、相手の TPM から、頼んだ TPM へ（相手の TPM 自身へではない）。
    assert!(second.dotted);
    assert_eq!(
        end(&second.from),
        ("w-orchard".to_owned(), "tpm".to_owned())
    );
    assert_eq!(end(&second.to), ("p".to_owned(), "tpm".to_owned()));
    assert_eq!(first.held, Some(40_000));
    assert_eq!(route.last, 50_000);
}

#[test]
fn 宛先の_project_の無い_ほかの_project_の_tpm_への頼みは_受け手を結ばない() {
    let ask = on(
        note("q", "ask-other-tpm", "tpm", "tpm", 10, None),
        "q",
        "opened",
    );
    let route = &build(&[ask])[0];
    let holder = route.holder.as_ref().unwrap();
    assert_eq!((holder.project.as_str(), holder.name.as_str()), ("", "tpm"));
}

#[test]
fn 答えの無い頼みの後に道の行が続いても_その頼みの受け手が持ち手() {
    let messages = vec![
        on(note("b", "brief", "tpm", "K", 10, None), "b", "opened"),
        on(
            note("q", "ask-review", "K", "K.staff", 20, None),
            "b",
            "picked",
        ),
        on(note("n", "notify", "tpm", "K", 30, None), "b", "named"),
    ];
    let route = &build(&messages)[0];
    let holder = route.holder.as_ref().unwrap();
    assert_eq!(holder.name, "K.staff");
    let heads: Vec<&str> = route.steps.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(heads, ["brief", "notify"], "答えの無い頼みは段にしない");
}

#[test]
fn 道を開いた頼みが読んだ記録に無ければ_古い道() {
    let messages = vec![on(
        note("d", "done", "K", "tpm", 70, Some("b")),
        "b",
        "reply",
    )];
    let route = &build(&messages)[0];
    assert!(route.old);
    assert_eq!(route.id, "b");
}

#[test]
fn 道は_最後に動いた時刻の新しい順() {
    let messages = vec![
        on(note("a", "brief", "tpm", "K", 10, None), "a", "opened"),
        on(note("b", "brief", "tpm", "K", 20, None), "b", "opened"),
        on(note("c", "done", "K", "tpm", 30, Some("a")), "a", "reply"),
    ];
    let ids: Vec<String> = build(&messages).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["a", "b"]);
}

#[test]
fn ceo_への問いも_product_manager_の段を足し_段の見出しは記録のまま() {
    let ask = Message {
        relayed_at: Some(20_000),
        ..on(note("q", "ask-ceo", "K", "tpm", 10, None), "q", "opened")
    };
    let answer = Message {
        pm_input_at: Some(80_000),
        ..on(
            note("a", "answer", "tpm", "K", 100, Some("q")),
            "q",
            "reply",
        )
    };
    let route = &build(&[ask.clone(), answer])[0];
    let s = |a: &str, b: &str, at, held| (a.to_owned(), b.to_owned(), at, held);
    assert_eq!(
        steps(route),
        [
            s("K", "tpm", 10, Some(10)),
            s("tpm", "PM", 20, Some(60)),
            s("tpm", "K", 100, None),
        ]
    );
    assert_eq!(route.steps[1].heading, "ask-ceo");
    assert!(!route.steps[1].estimated);
    // まだ答えていなければ、持ち手は Product Manager。
    let route = &build(&[ask])[0];
    assert!(route.holder.as_ref().unwrap().pm);
}
