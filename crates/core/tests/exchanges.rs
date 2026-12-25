//! 往復を作る。callboard の試験を写した物。
mod common;

use common::note;
use lightboard_core::exchanges::{Close, Holder, ball, build, held, idle};
use lightboard_core::messages::Message;

fn closes(notes: &[Message], since: Option<i64>) -> Vec<(String, Close)> {
    build(notes, since, None)
        .exchanges
        .iter()
        .map(|e| (notes[e.request].id.clone(), e.close))
        .collect()
}

#[test]
fn 返事は_返事の先が指す頼み_1_つだけを閉じる() {
    // brief-1 → brief-2（--after）→ done（brief-1 へ）→ done（brief-2 へ）。
    let notes = [
        note("b1", "brief", "tpm", "K", 0, None),
        note("b2", "brief", "tpm", "K", 10, None),
        note("d1", "done", "K", "tpm", 20, Some("b1")),
        note("m", "merged", "K", "tpm", 25, None),
        note("d2", "done", "K", "tpm", 30, Some("b2")),
    ];
    let built = build(&notes, None, None);
    assert_eq!(
        closes(&notes, None),
        [
            ("b1".to_owned(), Close::Replied(2)),
            ("b2".to_owned(), Close::Replied(4))
        ]
    );
    // 返事は片道に入らない。片道は merged だけ。
    assert_eq!(built.singles, [3]);
    assert_eq!(built.unlinked, 0);
}

#[test]
fn 間を飛ばした返事は_返事としては_その頼みだけを閉じる() {
    // 成果は、後の依頼書だけを指す: 前の依頼書は、返事が来たのでなく、済んだと見る。
    let notes = [
        note("b2", "brief", "tpm", "K", 0, None),
        note("b3", "brief", "tpm", "K", 10, None),
        note("d3", "done", "K", "tpm", 20, Some("b3")),
        // レビューは推さない: 新しい頼みに先に返しても、古い方は待ちのまま。
        note("r1", "ask-review", "K", "K.staff", 30, None),
        note("r2", "ask-review", "K", "K.staff", 40, None),
        note("v2", "review", "K.staff", "K", 50, Some("r2")),
    ];
    assert_eq!(
        closes(&notes, None),
        [
            ("b2".to_owned(), Close::Settled(2)),
            ("b3".to_owned(), Close::Replied(2)),
            ("r1".to_owned(), Close::Waiting),
            ("r2".to_owned(), Close::Replied(5)),
        ]
    );
}

#[test]
fn 同じ頼みへの_2_通目の返事は_片道にもならず_往復は初めの返事で閉じる() {
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("d1", "done", "K", "tpm", 10, Some("b")),
        note("d2", "done", "K", "tpm", 20, Some("b")),
    ];
    let built = build(&notes, None, None);
    assert_eq!(built.exchanges[0].close, Close::Replied(1));
    assert_eq!(built.singles, Vec::<usize>::new());
}

#[test]
fn 頼みが頼みを閉じる_取り消す依頼書は_前の依頼書の返事で_自分の往復も持つ() {
    let notes = [
        note("b2", "brief", "tpm", "K", 0, None),
        note("b3", "brief", "tpm", "K", 10, Some("b2")),
        note("d3", "done", "K", "tpm", 20, Some("b3")),
    ];
    assert_eq!(
        closes(&notes, None),
        [
            ("b2".to_owned(), Close::Replied(1)),
            ("b3".to_owned(), Close::Replied(2))
        ]
    );
    assert_eq!(build(&notes, None, None).singles, Vec::<usize>::new());
}

#[test]
fn dismiss_は_そのセッションへの返事の無い依頼書を取り消し_end_は_そのセッションの残りを閉じる() {
    let notes = [
        note("b1", "brief", "tpm", "K", 0, None),
        note("q", "ask-devops", "K", "tpm", 5, None),
        note("o", "brief", "tpm", "other", 6, None),
        note("x", "dismiss", "tpm", "K", 10, None),
        note("e", "end", "K", "tpm", 20, Some("x")),
    ];
    assert_eq!(
        closes(&notes, None),
        [
            ("b1".to_owned(), Close::Cancelled(3)),
            // 相談は dismiss では閉じず、end で「返事なしで終わった」。
            ("q".to_owned(), Close::Ended(4)),
            // ほかのセッションへの依頼書は、どちらも閉じない。
            ("o".to_owned(), Close::Waiting),
            ("x".to_owned(), Close::Replied(4)),
        ]
    );
}

#[test]
fn 返事の先が記録に無い返事と_頼みでない記録への返事は_片道() {
    let notes = [
        note("i", "incident", "K", "tpm", 0, None),
        note("n", "notify", "tpm", "K", 10, Some("i")),
        note("d", "done", "K", "tpm", 20, Some("gone")),
        note("a", "answer", "tpm", "K", 30, None),
    ];
    let built = build(&notes, None, None);
    assert_eq!(built.exchanges, []);
    assert_eq!(built.singles, [0, 1, 2, 3]);
    // 返事の見出しで、つながらなかった物（done と answer）。notify は数えない。
    assert_eq!(built.unlinked, 2);
}

#[test]
fn 付け始めた時刻より前の_返事の無い頼みは_待ちにせず片道にする_またぐ課題は後ろだけ往復() {
    let notes = [
        // 前: 依頼書に、返事の先の無い done が返った（つながらない）。
        note("b1", "brief", "tpm", "K", 0, None),
        note("d1", "done", "K", "tpm", 10, None),
        // 前に送り、後で返事の先の付いた返事が来た頼みは、往復。
        note("q", "ask-pm", "K", "tpm", 20, None),
        note("a", "answer", "tpm", "K", 110, Some("q")),
        // 後: 返事の無い頼みは待ち。
        note("b2", "brief", "tpm", "K", 120, None),
    ];
    let since = Some(100 * 1000);
    let built = build(&notes, since, None);
    assert_eq!(
        closes(&notes, since),
        [
            ("q".to_owned(), Close::Replied(3)),
            ("b2".to_owned(), Close::Waiting)
        ]
    );
    assert_eq!(built.singles, [0, 1]);
    assert_eq!(built.unlinked, 1);
    // 時刻の設定が無ければ、前の頼みも待ちに数える。
    assert_eq!(closes(&notes, None)[0], ("b1".to_owned(), Close::Waiting));
}

#[test]
fn 付け始めた時刻より前に済んだ課題は_dismiss_と_end_が在っても_往復にしない() {
    // 前の版の形: 返事（done・end）に返事の先が無い。依頼書には done が返っているので、「取り消した」と出すと、うその往復になる。
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("q", "ask-tpm", "K", "tpm", 5, None),
        note("d", "done", "K", "tpm", 10, None),
        note("x", "dismiss", "tpm", "K", 20, None),
        note("e", "end", "K", "tpm", 30, None),
    ];
    let built = build(&notes, Some(100 * 1000), None);
    assert_eq!(built.exchanges, []);
    assert_eq!(built.singles, [0, 1, 2, 3, 4]);
    assert_eq!(built.unlinked, 2);
}

#[test]
fn またぐ課題で_前の頼みは_後の_dismiss_や_end_で往復にならない_後の頼みは閉じる() {
    let notes = [
        note("b1", "brief", "tpm", "K", 0, None),
        note("d1", "done", "K", "tpm", 10, None),
        // ここから後（100 秒〜）。
        note("b2", "brief", "tpm", "K", 110, None),
        note("q2", "ask-devops", "K", "tpm", 120, None),
        note("x", "dismiss", "tpm", "K", 130, None),
        note("e", "end", "K", "tpm", 140, Some("x")),
    ];
    assert_eq!(
        closes(&notes, Some(100 * 1000)),
        [
            ("b2".to_owned(), Close::Cancelled(4)),
            ("q2".to_owned(), Close::Ended(5)),
            ("x".to_owned(), Close::Replied(5)),
        ]
    );
    assert_eq!(build(&notes, Some(100 * 1000), None).singles, [0, 1]);
}

#[test]
fn 知らない見出しは片道_ask_で始まる知らない見出しは頼み() {
    let notes = [
        note("x", "hello", "K", "tpm", 0, None),
        note("y", "ask-someone", "K", "tpm", 10, None),
    ];
    let built = build(&notes, None, None);
    assert_eq!(built.singles, [0]);
    assert_eq!(built.exchanges.len(), 1);
}

#[test]
fn 球の持ち手は_頼みの受け手で決まる_ask_pm_は_product_manager() {
    let holder = |heading, to| {
        build(&[note("x", heading, "K", to, 0, None)], None, None).exchanges[0].holder
    };
    assert_eq!(holder("ask-pm", "tpm"), Holder::Pm);
    assert_eq!(holder("ask-ceo", "tpm"), Holder::Pm);
    assert_eq!(holder("ask-tpm", "tpm"), Holder::Tpm);
    assert_eq!(holder("ask-devops", "tpm"), Holder::Tpm);
    assert_eq!(holder("ask-review", "K.staff"), Holder::Staff);
    assert_eq!(holder("brief", "K"), Holder::Member);
    assert_eq!(holder("dismiss", "K"), Holder::Member);
}

#[test]
fn 球の持ち手の帯は_重なりを_pm_staff_tpm_メンバーの順で塗り_隣の同じ持ち手をまとめ_待ちは今まで続く()
 {
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("r", "ask-review", "K", "K.staff", 10, None),
        note("v", "review", "K.staff", "K", 20, Some("r")),
        note("d", "done", "K", "tpm", 30, Some("b")),
        // 誰も持っていない間（30〜40）。
        note("q", "ask-pm", "K", "tpm", 40, None),
    ];
    let built = build(&notes, None, None);
    let spans: Vec<(i64, Option<i64>, Holder)> = ball(&notes, &built.exchanges)
        .into_iter()
        .map(|s| (s.from / 1000, s.to.map(|to| to / 1000), s.holder))
        .collect();
    assert_eq!(
        spans,
        [
            (0, Some(10), Holder::Member),
            (10, Some(20), Holder::Staff),
            (20, Some(30), Holder::Member),
            (40, None, Holder::Pm),
        ]
    );
}

#[test]
fn 持っていた長さは_持ち手ごとに足し_今も持っている分は今までを数える() {
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("d", "done", "K", "tpm", 10, Some("b")),
        note("q", "ask-pm", "K", "tpm", 20, None),
        note("a", "answer", "tpm", "K", 25, Some("q")),
        note("r", "ask-pm", "K", "tpm", 30, None),
    ];
    let spans = ball(&notes, &build(&notes, None, None).exchanges);
    assert_eq!(held(&spans, 60_000), [35_000, 0, 0, 10_000]);
    assert_eq!(idle(&spans, 0, 60_000), 15_000);
}

/// 1 時間（秒）。
const HOUR: i64 = 60 * 60;

#[test]
fn 相談に返事の先の無い返しが来て_頼んだ側が_1_時間より後も続けていれば_済んだと見る() {
    let ask = |id, heading| note(id, heading, "K", "tpm", 0, None);
    let back = note("n", "notify", "tpm", "K", 10, None);
    let later = |at| note("m", "merged", "K", "tpm", at, None);
    let close = |notes: &[Message]| build(notes, None, None).exchanges[0].close;
    for heading in ["ask-tpm", "ask-devops", "ask-lead"] {
        let notes = [ask("q", heading), back.clone(), later(10 + HOUR)];
        assert_eq!(close(&notes), Close::MovedOn(10_000), "{heading}");
        let built = build(&notes, None, None);
        // 返しが返事だったかは分からないので、指さない。
        assert_eq!(built.exchanges[0].closed_by(), None);
        // 持っていたのは、返しが来た時までと数える。
        assert_eq!(ball(&notes, &built.exchanges)[0].to, Some(10_000));
        // 返しは、片道の知らせとしても残る。
        assert_eq!(built.singles, [1, 2]);
    }
    // Product Manager への問いとレビューは、返事の先が必ず付くので、推さない。
    for heading in ["ask-pm", "ask-ceo", "ask-review"] {
        let notes = [ask("q", heading), back.clone(), later(10 + HOUR)];
        assert_eq!(close(&notes), Close::Waiting, "{heading}");
    }
    // 1 時間の内・返しが無い・返しがほかの頼みへの返事。
    let notes = [ask("q", "ask-tpm"), back.clone(), later(9 + HOUR)];
    assert_eq!(close(&notes), Close::Waiting);
    assert_eq!(close(&[ask("q", "ask-tpm"), later(HOUR)]), Close::Waiting);
    let notes = [
        ask("q", "ask-tpm"),
        ask("r", "ask-tpm"),
        note("n", "notify", "tpm", "K", 10, Some("r")),
        later(10 + HOUR),
    ];
    assert_eq!(close(&notes), Close::Waiting);
    // 後から返事が来れば、それが返事。
    let notes = [
        ask("q", "ask-tpm"),
        back,
        later(10 + HOUR),
        note("a", "notify", "tpm", "K", 20 + HOUR, Some("q")),
    ];
    assert_eq!(close(&notes), Close::Replied(3));
}

#[test]
fn 後の依頼書に成果が返っていれば_前の依頼書も済んだと見る() {
    let notes = [
        note("b1", "brief", "tpm", "K", 0, None),
        note("b2", "brief", "tpm", "K", 10, None),
        note("o", "brief", "tpm", "K.api", 15, None),
        note("d2", "done", "K", "tpm", 20, Some("b2")),
        note("b3", "brief", "tpm", "K", 30, None),
    ];
    assert_eq!(
        closes(&notes, None),
        [
            ("b1".to_owned(), Close::Settled(3)),
            ("b2".to_owned(), Close::Replied(3)),
            // ほかのメンバーへの物と、後に来た物は、待ちのまま。
            ("o".to_owned(), Close::Waiting),
            ("b3".to_owned(), Close::Waiting),
        ]
    );
}

#[test]
fn 課題のメンバーが居なくなれば_その前の頼みは返事待ちでなくなる_product_manager_への問いは残す() {
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("r", "ask-review", "K", "K.staff", 5, None),
        note("q", "ask-pm", "K", "tpm", 10, None),
        note("c", "brief", "tpm", "K", 30, None),
    ];
    let built = build(&notes, None, Some(20_000));
    let closes: Vec<_> = built.exchanges.iter().map(|e| e.close).collect();
    let left = Close::Left(20_000);
    // 居なくなった後の依頼書は、次に起こすメンバーを待っている。
    assert_eq!(closes, [left, left, Close::Waiting, Close::Waiting]);
    let spans = ball(
        &notes[..2],
        &build(&notes[..2], None, Some(20_000)).exchanges,
    );
    assert_eq!(spans.last().unwrap().to, Some(20_000));
}

#[test]
fn 課題のメンバーが居なくなっても_ceo_への問いは_前の_ask_pm_と同じく残す() {
    let notes = [
        note("b", "brief", "tpm", "K", 0, None),
        note("q", "ask-ceo", "K", "tpm", 10, None),
    ];
    let built = build(&notes, None, Some(20_000));
    let closes: Vec<_> = built.exchanges.iter().map(|e| e.close).collect();
    assert_eq!(closes, [Close::Left(20_000), Close::Waiting]);
}
