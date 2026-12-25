//! 課題のまとめ・課題 1 つ・本文の中の link。
mod common;

use common::note;
use lightboard_core::exchanges::{Close, Holder};
use lightboard_core::messages::Message;
use lightboard_core::tasks::{
    Answerer, Left, Status, Task, Thread, Turn, Waiting, chips, gist, line, shared_head, summarize,
};

fn keyed(key: &str, message: Message) -> Message {
    Message {
        key: Some(key.to_owned()),
        ..message
    }
}

fn names(tasks: &[Task]) -> Vec<(&str, &str, usize)> {
    let tasks = tasks.iter();
    tasks
        .map(|t| (t.project.as_str(), t.key.as_str(), t.count))
        .collect()
}

#[test]
fn 点の前の_key_でまとめ_最新の記録の新しい順に並べる() {
    let tasks = summarize(
        vec![
            keyed(
                "A-1.staff",
                note("v", "review", "A-1.staff", "A-1", 40, Some("r")),
            ),
            keyed("B-2", note("m", "merged", "B-2", "tpm", 30, None)),
            keyed("A-1", note("r", "ask-review", "A-1", "A-1.staff", 20, None)),
            keyed("A-1", note("b", "brief", "tpm", "A-1", 10, None)),
            // 課題の Key の形でない物と、Key の無い物は数えない。
            keyed("a b", note("x", "notify", "tpm", "x", 50, None)),
            Message {
                key: None,
                ..note("y", "notify", "tpm", "y", 60, None)
            },
        ],
        &[],
        None,
        &Left::default(),
    );
    assert_eq!(names(&tasks), [("p", "A-1", 3), ("p", "B-2", 1)]);
    let task = &tasks[0];
    assert_eq!((task.first, task.last), (10_000, 40_000));
    assert_eq!(
        (task.heading.as_str(), task.head.as_str()),
        ("review", "本文 v")
    );
    // 帯は、レビューの間は Staff、残りは課題のメンバーで、今も続く。
    let ball: Vec<_> = task.ball.iter().map(|s| (s.holder, s.to)).collect();
    assert_eq!(
        ball,
        [
            (Holder::Member, Some(20_000)),
            (Holder::Staff, Some(40_000)),
            (Holder::Member, None)
        ]
    );
}

#[test]
fn 今の様子は_返事待ちなら前の持ち手と_その者へのいちばん古い頼み() {
    let status =
        |messages: Vec<Message>| summarize(messages, &[], None, &Left::default())[0].status;
    let brief = || note("b", "brief", "tpm", "K", 10, None);
    assert_eq!(
        status(vec![
            brief(),
            note("q1", "ask-pm", "K", "tpm", 30, None),
            note("q2", "ask-pm", "K", "tpm", 20, None),
        ]),
        Status::Waiting(Waiting {
            holder: Holder::Pm,
            since: 20_000,
            count: 3
        })
    );
    let done = note("d", "done", "K", "tpm", 20, Some("b"));
    assert_eq!(status(vec![brief(), done.clone()]), Status::Idle);
    let end = note("e", "end", "K", "tpm", 30, None);
    assert_eq!(status(vec![brief(), done, end]), Status::Done);
}

#[test]
fn 答える番は_課題のメンバーでない者が答える_返事の無い頼みだけ_ほかの_project_の_tpm_は分ける() {
    let to = |message: Message, project: &str| Message {
        to_project: Some(project.to_owned()),
        ..message
    };
    let messages = vec![
        // 課題のメンバーが受けた依頼書は、番にしない。
        note("b", "brief", "tpm", "K", 10, None),
        note("q1", "ask-pm", "K", "tpm", 20, None),
        note("q2", "ask-review", "K", "K.staff", 30, None),
        // 返事の来た相談は、番にしない。
        note("q3", "ask-tpm", "K", "tpm", 40, None),
        note("a3", "answer", "tpm", "K", 41, Some("q3")),
        note("q4", "ask-tpm", "K", "tpm", 50, None),
        to(
            note("q5", "ask-other-tpm", "tpm", "tpm", 60, None),
            "w-orchard",
        ),
        // 宛先の project の無い前の記録も、ほかの project の TPM。
        note("q6", "ask-other-tpm", "tpm", "tpm", 70, None),
    ];
    let task = &summarize(messages, &[], None, &Left::default())[0];
    let turn = |id: &str, from: &str, to: &str, answerer, since, to_project: Option<&str>| Turn {
        id: id.to_owned(),
        heading: String::new(),
        from: from.to_owned(),
        to: to.to_owned(),
        answerer,
        since,
        to_project: to_project.map(str::to_owned),
    };
    let got: Vec<Turn> = task
        .turns
        .iter()
        .map(|t| Turn {
            heading: String::new(),
            ..t.clone()
        })
        .collect();
    assert_eq!(
        got,
        [
            turn("q1", "K", "tpm", Answerer::Pm, 20_000, None),
            turn("q2", "K", "K.staff", Answerer::Review, 30_000, None),
            turn("q4", "K", "tpm", Answerer::Tpm, 50_000, None),
            turn(
                "q5",
                "tpm",
                "tpm",
                Answerer::OtherTpm,
                60_000,
                Some("w-orchard")
            ),
            turn("q6", "tpm", "tpm", Answerer::OtherTpm, 70_000, None),
        ]
    );
    assert_eq!(task.turns[0].heading, "ask-pm");
}

#[test]
fn 同じ_key_でも_project_が違えば別の課題() {
    let other = |message| Message {
        project: "q".to_owned(),
        ..message
    };
    let messages = vec![
        note("b", "brief", "tpm", "K", 10, None),
        note("d", "done", "K", "tpm", 20, Some("b")),
        // 別の project の、同じ id の依頼書。
        other(note("b", "brief", "tpm", "K", 30, None)),
    ];
    let tasks = summarize(messages.clone(), &[], None, &Left::default());
    assert_eq!(names(&tasks), [("q", "K", 1), ("p", "K", 2)]);
    assert!(tasks[0].status.holder().is_some());
    assert_eq!(tasks[1].status, Status::Idle);

    // 課題 1 つは、最新の記録の在る project だけを出し、ほかの project の名も渡す。
    let thread = Thread::new("K", None, messages, &[], None, &Left::default()).unwrap();
    assert_eq!((thread.project.as_str(), thread.messages.len()), ("q", 1));
    assert_eq!(thread.projects, ["p", "q"]);
    assert_eq!(
        Thread::new("K", None, Vec::new(), &[], None, &Left::default()),
        None
    );
}

#[test]
fn ほかの_project_の_tpm_の返事は_頼みの課題に入って頼みを閉じる() {
    let placed = |project: &str, key: &str, message| Message {
        project: project.to_owned(),
        ..keyed(key, message)
    };
    // 頼んだ側（p）の記録。課題の Key を付けた頼み 2 つと、付けずに送った頼み（Key は tpm。p の TPM メンバーの行）。
    let asked = vec![
        note("b", "brief", "tpm", "K", 5, None),
        note("d", "done", "K", "tpm", 8, Some("b")),
        note("a", "ask-other-tpm", "tpm", "tpm", 10, None),
        note("a2", "ask-other-tpm", "tpm", "tpm", 11, None),
        placed(
            "p",
            "tpm",
            note("u", "ask-other-tpm", "tpm", "tpm", 12, None),
        ),
        // 同じ project の返事の形の記録は、頼みの課題に足さない（返事の先の id は、相手の project の物）。
        placed(
            "p",
            "tpm",
            note("s", "notify-other-tpm", "tpm", "tpm", 18, Some("a")),
        ),
    ];
    // 返した側（q）の記録。課題の Key を付けずに返した物（tpm）と、付けて返した物（Q-9）。
    let replies = vec![
        placed(
            "q",
            "tpm",
            note("r", "notify-other-tpm", "tpm", "tpm", 20, Some("a")),
        ),
        placed(
            "q",
            "tpm",
            note("w", "notify-other-tpm", "tpm", "tpm", 21, Some("u")),
        ),
        placed(
            "q",
            "Q-9",
            note("k", "notify-other-tpm", "tpm", "tpm", 22, Some("a2")),
        ),
        // 頼みでない物への返事と、返事の先の無い知らせは足さない。
        placed(
            "q",
            "tpm",
            note("y", "notify-other-tpm", "tpm", "tpm", 23, Some("b")),
        ),
        placed(
            "q",
            "tpm",
            note("n", "notify-other-tpm", "tpm", "tpm", 25, None),
        ),
    ];
    let tasks = summarize(asked.clone(), &replies, None, &Left::default());
    assert_eq!(names(&tasks), [("p", "K", 6), ("p", "tpm", 3)]);
    assert!(tasks.iter().all(|task| task.status == Status::Idle));

    // 課題 1 つ。足した返事は、出す project と「この Key の在る project」を決めるのに使わない（q の記録の方が新しくても）。
    let own: Vec<Message> = asked
        .iter()
        .filter(|m| m.key.as_deref() == Some("K"))
        .cloned()
        .collect();
    let thread = Thread::new("K", None, own.clone(), &replies, None, &Left::default()).unwrap();
    assert_eq!(
        (thread.project.as_str(), thread.projects.as_slice()),
        ("p", ["p".to_owned()].as_slice())
    );
    let ids: Vec<_> = thread
        .messages
        .iter()
        .map(|m| (m.project.as_str(), m.id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            ("p", "b"),
            ("p", "d"),
            ("p", "a"),
            ("p", "a2"),
            ("q", "r"),
            ("q", "k")
        ]
    );
    let closes: Vec<_> = thread
        .built
        .exchanges
        .iter()
        .map(|e| (e.request, e.close, e.holder))
        .collect();
    assert_eq!(
        closes,
        [
            (0, Close::Replied(1), Holder::Member),
            (2, Close::Replied(4), Holder::Tpm),
            (3, Close::Replied(5), Holder::Tpm),
        ]
    );

    // 返事が来るまでは、TPM の返事待ち。
    let tasks = summarize(asked, &replies[1..], None, &Left::default());
    assert_eq!(tasks[0].key, "K");
    assert_eq!(tasks[0].status.holder(), Some(Holder::Tpm));
}

#[test]
fn メンバーがみな終わった課題は済み_1_人でも居れば返事待ち() {
    let messages = || vec![keyed("K", note("b", "brief", "tpm", "K", 10, None))];
    let status = |sessions: &[(&str, &str, Option<i64>)]| {
        let sessions = sessions.iter().copied();
        summarize(messages(), &[], None, &Left::new(sessions))[0].status
    };
    // 記録の project の名は、folder の path の、英数字でない字を `-` にした物。
    let messages_in = |project: &str| {
        let message = messages().remove(0);
        vec![Message {
            project: project.to_owned(),
            ..message
        }]
    };
    let left = Left::new([("/home/ann/rose.bed", "K", Some(20_000))]);
    let thread = |project| Thread::new("K", None, messages_in(project), &[], None, &left).unwrap();
    assert_eq!(thread("-home-ann-rose-bed").status, Status::Done);
    assert!(thread("-home-ann-rose").status.holder().is_some());

    assert_eq!(status(&[("p", "K", Some(20_000))]), Status::Done);
    let again = [("p", "K", Some(20_000)), ("p", "K", None)];
    assert!(status(&again).holder().is_some());
    // 居なくなった後に、次の依頼書が来た。
    assert!(status(&[("p", "K", Some(5_000))]).holder().is_some());
    // Staff Engineer メンバーが終わっても、課題は閉じていない。
    assert!(status(&[("p", "K.staff", Some(20_000))]).holder().is_some());
}

#[test]
fn project_の名に共通の頭は_区切りの所まで() {
    assert_eq!(
        shared_head(&["-home-ann-rose", "garden", "-home-ann-rose-bed"]),
        "-home-ann-"
    );
    assert_eq!(shared_head(&["-home-ann-rose", "garden"]), "");
    assert_eq!(shared_head(&["-a-b", "-c-d"]), "-");
    assert_eq!(shared_head(&["rose-a", "rose-b"]), "");
    assert_eq!(shared_head(&[]), "");
}

#[test]
fn 答えは_json_で往復しても同じ() {
    let messages = vec![
        note("b", "brief", "tpm", "K", 10, None),
        note("q", "ask-pm", "K", "tpm", 20, None),
        note("a", "answer", "tpm", "K", 30, Some("q")),
    ];
    let thread = Thread::new("K", None, messages, &[], None, &Left::default()).unwrap();
    let json = serde_json::to_string(&thread).unwrap();
    assert_eq!(serde_json::from_str::<Thread>(&json).unwrap(), thread);
}

#[test]
fn 本文の頭は_見出しを外し_url_を短くして_1_行にする() {
    let of = |text: &str| {
        line(&Message {
            text: text.to_owned(),
            ..note("m", "merged", "K", "tpm", 0, None)
        })
    };
    assert_eq!(
        of("【merged】https://github.com/o/r/pull/7 段 1:\n入れた  http://a/b"),
        "r#7 段 1: 入れた a/…"
    );
    // URL に空白なしで続く字と、字の途中の URL。前後の字は、みな残す。
    let pull = "https://github.com/o/r/pull/4";
    for (text, want) in [
        (
            format!("{pull}（まだ直さない）を見て"),
            "r#4（まだ直さない）を見て",
        ),
        (format!("{pull}を見た"), "r#4を見た"),
        (
            "http://a/p/K/review-3.html、判定は保留".to_owned(),
            "review-3、判定は保留",
        ),
        (
            "結果: https://example.com/a（表）の 2 行目".to_owned(),
            "結果: example.com/…（表）の 2 行目",
        ),
        (
            format!("見た（{pull}）。[次]({pull}), 済"),
            "見た（r#4）。[次](r#4), 済",
        ),
        (
            "http://a と https:// と http".to_owned(),
            "a と https:// と http",
        ),
    ] {
        assert_eq!(of(&text), want);
    }
    assert_eq!(of("【merged】http://a/p/K/brief-3.html"), "brief-3");
    assert_eq!(of(&"あ".repeat(120)), "あ".repeat(120));
    assert_eq!(of(&"あ".repeat(121)), "あ".repeat(120) + "…");
}

#[test]
fn 本文の_url_は_ページと_pr_だけを短い名にする() {
    let found = |text: &str| -> Vec<(String, String)> {
        let chips = chips(text).into_iter();
        chips.map(|chip| (chip.label, chip.href)).collect()
    };
    let pair = |label: &str, href: &str| (label.to_owned(), href.to_owned());
    let page = "http://127.0.0.1:9/p/t-1/result-2.html";
    assert_eq!(
        found(&format!(
            "【done】{page} 要点: https://github.com/o/garden/pull/291 を入れた／https://example.com/x と {page}（同じ物）"
        )),
        [
            pair("result-2", page),
            pair("garden#291", "https://github.com/o/garden/pull/291")
        ]
    );
    // 後ろに続く ASCII の記号は、URL に入れない。
    assert_eq!(
        found(r#"(see https://github.com/o/r/pull/7), "http://a/p/K/plan-2.html"."#),
        [
            pair("r#7", "https://github.com/o/r/pull/7"),
            pair("plan-2", "http://a/p/K/plan-2.html")
        ]
    );
    // PR の中の画面も、その PR の名で出す。
    let files = "https://github.com/o/r/pull/7/commits/12";
    assert_eq!(found(files), [pair("r#7", files)]);
    assert_eq!(found("https://github.com/o/r/pull/x7"), []);
    assert_eq!(
        found("javascript:alert(1) httpx://a/b-1.html http://a/b.html http"),
        []
    );
}

#[test]
fn 行に出す本文は_頭の_link_と_その後の字に分ける() {
    let split = |text: &str| {
        let mut message = note("m", "review", "a", "b", 0, None);
        message.text = text.to_owned();
        let (chips, rest) = gist(&message, 2);
        let labels: Vec<_> = chips.into_iter().map(|chip| chip.label).collect();
        (labels.join(","), rest)
    };
    let page = "http://shelf.example/p/T-1/review-3.html";
    let pull = |n: u8| format!("https://github.com/o/repo/pull/{n}");
    let pair = |labels: &str, rest: &str| (labels.to_owned(), rest.to_owned());
    // 頭の link は、字の方には 2 度書かない。間に在る物は、読めるように字にも残す。
    let text = format!("【review】{page} 判定: よい {} も", pull(4));
    assert_eq!(
        split(&text),
        pair("review-3,repo#4", "判定: よい repo#4 も")
    );
    let text = format!("{}（まだ）、{}", pull(4), pull(40));
    assert_eq!(split(&text), pair("repo#4,repo#40", "（まだ）、repo#40"));
    let text = format!("{} {} {}", pull(1), pull(2), pull(3));
    assert_eq!(split(&text), pair("repo#1,repo#2", "repo#3"));
    assert_eq!(split("水を\nやる"), pair("", "水を やる"));
}

#[test]
fn director_への頼みは_director_の番_director_からの指示は受けた_tpm_の番() {
    let to = |message: Message, project: &str| Message {
        to_project: Some(project.to_owned()),
        ..message
    };
    let messages = vec![
        // 上へ（下の project の TPM → Director）。
        to(note("u", "ask-director", "tpm", "tpm", 10, None), "w-hq"),
        // 下へ（Director → 下の project の TPM）。答えるのは受けた TPM。
        to(note("i", "instruct", "tpm", "tpm", 20, None), "w-garden"),
        // 前の見出しも、今までどおり。
        to(note("o", "ask-other-tpm", "tpm", "tpm", 30, None), "w-pond"),
    ];
    let task = &summarize(messages, &[], None, &Left::default())[0];
    let got: Vec<(&str, Answerer, Option<&str>)> = task
        .turns
        .iter()
        .map(|t| (t.id.as_str(), t.answerer, t.to_project.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            // Director が答える（t-rjfm）。
            ("u", Answerer::Director, Some("w-hq")),
            // 受けた TPM が答える（t-rjfm）。
            ("i", Answerer::Tpm, Some("w-garden")),
            ("o", Answerer::OtherTpm, Some("w-pond")),
        ]
    );
}

#[test]
fn director_との答えも_返した側の記録から頼みの課題に足し_頼みを閉じる() {
    let placed = |project: &str, message| Message {
        project: project.to_owned(),
        ..message
    };
    // 頼んだ側の記録: 下の project（p）から Director へ。Director（hq）から下の project へ。
    let asked = vec![
        placed("p", note("u", "ask-director", "tpm", "tpm", 10, None)),
        placed("hq", note("i", "instruct", "tpm", "tpm", 11, None)),
        placed("p", note("o", "ask-other-tpm", "tpm", "tpm", 12, None)),
    ];
    // 返した側の記録。
    let replies = vec![
        placed(
            "hq",
            note("r", "director-notify", "tpm", "tpm", 20, Some("u")),
        ),
        placed(
            "p",
            note("s", "report-director", "tpm", "tpm", 21, Some("i")),
        ),
        placed(
            "q",
            note("n", "notify-other-tpm", "tpm", "tpm", 22, Some("o")),
        ),
    ];
    let tasks = summarize(asked, &replies, None, &Left::default());
    let got: Vec<(&str, usize, bool)> = tasks
        .iter()
        .map(|t| (t.project.as_str(), t.count, t.turns.is_empty()))
        .collect();
    // どの頼みにも答えが足され、答える番が残らない。
    assert_eq!(got, [("p", 4, true), ("hq", 2, true)]);
}
