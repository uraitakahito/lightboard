//! 筋に添える CI。callboard の試験を写した物。
use lightboard_core::graph::ci::{
    Attempt, Ci, Repo, Run, Source, Span, State, build, key_of_branch,
};
use lightboard_core::period::Window;

/// 2026-12-17T00:00:00Z。
const T0: i64 = 1_797_465_600_000;
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const WINDOW: Window = Window {
    from: T0,
    to: T0 + 24 * HOUR,
};

const fn m(minutes: i64) -> i64 {
    T0 + minutes * MINUTE
}

/// 10 分から 20 分まで動いて通った試み。
fn run() -> Run {
    Run {
        repo: "octo/hello".to_owned(),
        run: 7,
        attempt: 1,
        workflow: ".github/workflows/ci.yml".to_owned(),
        event: "pull_request".to_owned(),
        branch: Some("app-12/impl".to_owned()),
        status: "completed".to_owned(),
        conclusion: Some("success".to_owned()),
        started: m(10),
        ended: Some(m(20)),
        jobs_known: true,
        seen: m(20),
        running: vec![(m(10), Some(m(20)))],
        ..Run::default()
    }
}

/// 10 分から動いていて、`seen` に見た時は、まだ終わっていなかった試み。
fn unfinished(seen: i64) -> Run {
    Run {
        status: "in_progress".to_owned(),
        conclusion: None,
        ended: None,
        seen,
        running: vec![(m(10), None)],
        ..run()
    }
}

fn source(runs: Vec<Run>) -> Source {
    Source {
        state: State::Running,
        state_since: Some(T0),
        resumes: None,
        repos: vec![Repo {
            name: "octo/hello".to_owned(),
            until: Some(m(60)),
            since: Some(T0 - HOUR),
            failures: 0,
        }],
        runs,
        truncated: false,
    }
}

/// 筋の Key を、照らす名と結ぶ筋の Key の組にする（筋の Key は自身と照らす）。
fn lanes<'a>(keys: &'a [&'a str]) -> impl Iterator<Item = (&'a str, &'a str)> {
    keys.iter().map(|key| (*key, *key))
}

/// 今（61 分）の答え。
fn answer(source: &Source) -> Ci {
    build(source, WINDOW, m(61), lanes(&["APP-12", "t-a1b2"]))
}

fn one(run: Run) -> Attempt {
    let mut attempts = answer(&source(vec![run])).attempts;
    assert_eq!(attempts.len(), 1);
    attempts.remove(0)
}

fn span(start: i64, end: i64) -> Span {
    Span {
        start: m(start),
        end: m(end),
    }
}

#[test]
fn branch_の名から_key_を読む() {
    for (branch, key) in [
        ("app-12/impl", Some("app-12")),
        ("APP-12/impl", Some("APP-12")),
        ("t-a1b2/a/b", Some("t-a1b2")),
        ("gh-12/fix", Some("gh-12")),
        // roster のローカルの番号の Key と、外へ書く名の Key（子の課題の branch も頭は同じ）。
        ("local-1/impl", Some("local-1")),
        ("example-1/sub-a1b2-impl", Some("example-1")),
        ("main", None),
        ("app-12", None),
        ("app-12/", None),
        ("t-a1b/impl", None),
        ("t-a1b2c/impl", None),
        ("app-/impl", None),
        ("a-1/impl", None),
        ("1a-1/impl", None),
        ("dependabot/npm_and_yarn/x-1", None),
        ("日本-1/impl", None),
    ] {
        assert_eq!(key_of_branch(branch), key, "{branch}");
    }
}

#[test]
fn push_の試みは_merge_の_commit_の_1_行目から_key_を読む() {
    const MERGE: &str = "Merge pull request #12 from octo/t-a1b2/rewait";
    let on_main = |title: &str| Run {
        event: "push".to_owned(),
        branch: Some("main".to_owned()),
        title: Some(title.to_owned()),
        ..run()
    };
    let merged = one(on_main(MERGE));
    assert_eq!(merged.key.as_deref(), Some("t-a1b2"));
    assert_eq!(merged.lane.as_deref(), Some("t-a1b2"));
    for title in [
        "版を上げる (#12)",
        "Merge pull request #1 from octo/main",
        "Merge branch 'app-12/impl'",
    ] {
        assert_eq!(one(on_main(title)).key, None, "{title}");
    }
    // push でない run の題は、その run の課題の物とは限らない。
    let other = Run {
        event: "workflow_run".to_owned(),
        ..on_main(MERGE)
    };
    assert_eq!(one(other).key, None);
}

#[test]
fn 定期の_run_と手で起こした_run_は_課題に結ばない() {
    for event in ["schedule", "workflow_dispatch"] {
        for branch in ["main", "app-12/impl"] {
            let unbound = one(Run {
                event: event.to_owned(),
                branch: Some(branch.to_owned()),
                title: Some("Merge pull request #12 from octo/t-a1b2/rewait".to_owned()),
                ..run()
            });
            assert_eq!((unbound.key, unbound.lane), (None, None), "{event}");
        }
    }
}

#[test]
fn 筋は大小を見ずに合わせ_図に無い課題は_key_だけを返す() {
    let known = one(run());
    assert_eq!(known.key.as_deref(), Some("app-12"));
    assert_eq!(known.lane.as_deref(), Some("APP-12"));
    let absent = one(Run {
        branch: Some("app-13/impl".to_owned()),
        ..run()
    });
    assert_eq!(absent.key.as_deref(), Some("app-13"));
    assert_eq!(absent.lane, None);
}

#[test]
fn 外へ書く名でも筋に結び_同じ名なら先に渡した筋に結ぶ() {
    let on = |branch: &str, keys: &[(&str, &str)]| {
        let source = source(vec![Run {
            branch: Some(branch.to_owned()),
            ..run()
        }]);
        let mut attempts = build(&source, WINDOW, m(61), keys.iter().copied()).attempts;
        let attempt = attempts.remove(0);
        (attempt.key, attempt.lane)
    };
    let pair = |key: &str, lane: &str| (Some(key.to_owned()), Some(lane.to_owned()));
    // 名簿の Key が local-1 で、外へ書く名が EXAMPLE-1 のセッションの筋。GitHub の名は branch の頭に来ない。
    let keys = [
        ("local-1", "local-1"),
        ("EXAMPLE-1", "local-1"),
        ("example/repo#1", "local-1"),
    ];
    assert_eq!(on("example-1/impl", &keys), pair("example-1", "local-1"));
    assert_eq!(on("EXAMPLE-1/impl", &keys), pair("example-1", "local-1"));
    assert_eq!(on("local-1/impl", &keys), pair("local-1", "local-1"));
    assert_eq!(
        on("example-2/impl", &keys),
        (Some("example-2".to_owned()), None)
    );
    // 筋の Key 自身を先に渡せば、同じ名の外へ書く名より勝つ。
    let both = [("EXAMPLE-1", "EXAMPLE-1"), ("example-1", "local-1")];
    assert_eq!(on("example-1/impl", &both), pair("example-1", "EXAMPLE-1"));
}

#[test]
fn runner_待ちは_どの_job_も動かない_3_分より長い間だけ() {
    let waited = one(Run {
        started: m(0),
        ended: Some(m(40)),
        // ちょうど 3 分の待ち・途中で動いた待ち・実行の中の待ち。
        waiting: vec![
            (m(30), Some(m(34))),
            (m(0), Some(m(3))),
            (m(5), Some(m(20))),
        ],
        running: vec![
            (m(3), Some(m(5))),
            (m(10), Some(m(12))),
            (m(20), Some(m(40))),
        ],
        ..run()
    });
    assert_eq!(waited.waiting, [span(5, 10), span(12, 20)]);
    assert_eq!(waited.running, [span(3, 5), span(10, 12), span(20, 40)]);
}

#[test]
fn 待ちの長さは_期間で切る前の物で見る() {
    let before = one(Run {
        started: m(-10),
        waiting: vec![(m(-10), Some(m(1)))],
        running: vec![(m(1), Some(m(2)))],
        ended: Some(m(2)),
        ..run()
    });
    assert_eq!(before.waiting, [span(0, 1)]);
}

#[test]
fn 終わっていない試みは_最後に見た時刻で切る() {
    let live = one(unfinished(m(55)));
    assert_eq!((live.live, live.end), (true, None));
    assert_eq!(live.running, [span(10, 55)]);
}

#[test]
fn しばらく見ていない試みは_走っているとしない() {
    for state in [State::Running, State::Waiting] {
        let live = |seen: i64| {
            let source = Source {
                state,
                ..source(vec![unfinished(seen)])
            };
            answer(&source).attempts[0].live
        };
        assert!(live(m(51)), "{state:?}");
        assert!(!live(m(51) - 1), "{state:?}");
    }
}

#[test]
fn 過去の期間と_収集が止まっている時は_走っているとしない() {
    let past = Window {
        to: m(20),
        ..WINDOW
    };
    let past = build(
        &source(vec![unfinished(m(55))]),
        past,
        m(61),
        lanes(&["APP-12"]),
    );
    assert!(!past.attempts[0].live);
    assert_eq!(past.attempts[0].running, [span(10, 20)]);
    let stopped = answer(&Source {
        state: State::Stopped,
        ..source(vec![unfinished(m(55))])
    });
    let attempt = &stopped.attempts[0];
    assert_eq!((attempt.live, attempt.end), (false, None));
    assert_eq!(attempt.running, [span(10, 55)]);
}

#[test]
fn job_の中身がまだ無ければ_試みの状態から_1_本にする() {
    let bare = |status: &str, ended: Option<i64>| Run {
        status: status.to_owned(),
        ended,
        jobs_known: false,
        running: Vec::new(),
        ..unfinished(m(30))
    };
    let whole = |status: &str, ended| {
        let attempt = one(bare(status, ended));
        (attempt.running, attempt.waiting)
    };
    assert_eq!(whole("in_progress", None), (vec![span(10, 30)], vec![]));
    assert_eq!(
        whole("completed", Some(m(20))),
        (vec![span(10, 20)], vec![])
    );
    for status in ["queued", "requested"] {
        assert_eq!(whole(status, None), (vec![], vec![span(10, 30)]));
    }
    let none = |run: Run| answer(&source(vec![run])).attempts.is_empty();
    // 承認や並びの待ちは、runner の待ちではない。
    for status in ["waiting", "pending"] {
        assert!(none(bare(status, None)), "{status}");
    }
    // 待ち始めて 3 分までは、描く物が無い。
    assert!(none(Run {
        seen: m(13),
        ..bare("queued", None)
    }));
}

#[test]
fn 落ちた印は_落ちと時間の上限に付け_ほかの取り消しには付けない() {
    let failed_at = |conclusion: &str, hit_time_limit: bool| {
        let run = Run {
            conclusion: Some(conclusion.to_owned()),
            hit_time_limit,
            ..run()
        };
        one(run).failed_at
    };
    for conclusion in ["failure", "timed_out", "startup_failure"] {
        assert_eq!(failed_at(conclusion, false), Some(m(20)), "{conclusion}");
    }
    assert_eq!(failed_at("cancelled", true), Some(m(20)));
    for conclusion in ["success", "cancelled", "skipped", "action_required"] {
        assert_eq!(failed_at(conclusion, false), None, "{conclusion}");
    }
}

#[test]
fn 期間に描く物の無い試みは返さず_区間の無い落ちは返す() {
    let ended = |conclusion: &str, running| Run {
        conclusion: Some(conclusion.to_owned()),
        running,
        ..run()
    };
    let outside = Run {
        started: m(-20),
        ended: Some(m(-10)),
        ..ended("failure", vec![(m(-20), Some(m(-10)))])
    };
    let skipped = ended("skipped", Vec::new());
    assert!(answer(&source(vec![outside, skipped])).attempts.is_empty());
    let broken = one(ended("startup_failure", Vec::new()));
    assert_eq!(broken.failed_at, Some(m(20)));
    // 期間より後に落ちた試みは、期間の中の実行だけ。
    let after = WINDOW.to + HOUR;
    let later = one(Run {
        ended: Some(after),
        ..ended("failure", vec![(m(10), Some(after))])
    });
    assert_eq!(later.failed_at, None);
    assert_eq!(later.running[0].end, WINDOW.to);
}

#[test]
fn いちばん古い取り終わりと_期間に掛かる記録の始まりを返す() {
    let mut two = source(Vec::new());
    two.repos.push(Repo {
        name: "octo/late".to_owned(),
        until: Some(m(50)),
        since: Some(m(5)),
        failures: 2,
    });
    let both = answer(&two);
    assert_eq!((both.until, both.since), (Some(m(50)), Some(m(5))));
    assert_eq!(both.repos, two.repos);
    // 1 度も取れていない repo が在れば、どこまでかは言えない。
    two.repos[1].until = None;
    assert_eq!(answer(&two).until, None);
    // 期間の前からの記録なら、始まりは返さない。
    assert_eq!(answer(&source(Vec::new())).since, None);
    two.repos.clear();
    assert_eq!(answer(&two).until, None);
}

#[test]
fn 再開の時刻は_待っていて_まだ来ていない時だけ返す() {
    let resumes = |state: State, at: i64| {
        let source = Source {
            state,
            resumes: Some(at),
            ..source(Vec::new())
        };
        answer(&source).resumes
    };
    assert_eq!(resumes(State::Waiting, m(80)), Some(m(80)));
    assert_eq!(resumes(State::Waiting, m(60)), None);
    assert_eq!(resumes(State::Stopped, m(80)), None);
}

#[test]
fn 試みは始まりの順に並べ_渡した順に依らない() {
    let late = Run {
        run: 8,
        started: m(30),
        ended: Some(m(31)),
        running: vec![(m(30), Some(m(31)))],
        ..run()
    };
    let again = Run {
        attempt: 2,
        ..run()
    };
    let a = answer(&source(vec![late.clone(), again.clone(), run()]));
    let b = answer(&source(vec![run(), again, late]));
    assert_eq!(a, b);
    let order: Vec<_> = a.attempts.iter().map(|a| (a.run, a.attempt)).collect();
    assert_eq!(order, [(7, 1), (7, 2), (8, 1)]);
}
