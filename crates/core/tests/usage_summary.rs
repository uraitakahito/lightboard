//! 使用量をまとめる計算（全体・役割ごと・課題ごと・model と役割ごとの行列・時ごと）。
use std::collections::HashMap;

use lightboard_core::period::Window;
use lightboard_core::usage::summary::*;

fn session(id: &str, labels: &[(&str, &str)]) -> Session {
    Session {
        id: id.to_owned(),
        labels: labels
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        cli: None,
    }
}

/// main の API リクエストの行。額は、段の額の計。
fn main(session_id: &str, peak_total_input_tokens: i64, buckets: &[(i32, i64, i64)]) -> Row {
    Row {
        session_id: session_id.to_owned(),
        from_at: 0,
        to_at: 0,
        model: "claude-opus-5-5".to_owned(),
        agent: None,
        effort: None,
        api_request_count: buckets.iter().map(|b| b.1).sum(),
        cost: buckets.iter().map(|b| b.2).sum(),
        total_input_tokens: 0,
        output_tokens: 0,
        peak_total_input_tokens,
        buckets: buckets
            .iter()
            .map(|&(bucket, api_request_count, cost)| Bucket {
                bucket,
                api_request_count,
                cost,
            })
            .collect(),
        long: None,
        long_threshold: None,
    }
}

fn helper(session_id: &str, peak_total_input_tokens: i64, buckets: &[(i32, i64, i64)]) -> Row {
    Row {
        agent: Some("Explore".to_owned()),
        ..main(session_id, peak_total_input_tokens, buckets)
    }
}

#[test]
fn 行が無ければ_どの数も_0_で_表は空() {
    assert_eq!(summarize(&[], &[]), Summary::default());
    // セッションだけ在って行が無くても、数えない。
    let summary = summarize(&[], &[session("a", &[("tpm.role", "se")])]);
    assert_eq!(summary, Summary::default());
}

#[test]
fn 中央と上から_1_割は_その順位のリクエストが入る段の下の端() {
    let sessions = [session("a", &[("tpm.role", "se")])];
    // 10 リクエスト: 段 0 に 1・段 1 に 1・段 2 に 2・段 4 に 4・段 9 に 2。5 番目は段 4、9 番目は段 9。
    let rows = [
        main("a", 60_000, &[(0, 1, 10), (1, 1, 10), (2, 2, 20)]),
        main("a", 230_000, &[(4, 4, 40), (9, 2, 20)]),
    ];
    let role = &summarize(&rows, &sessions).roles[0];
    assert_eq!(role.median, Some(100_000));
    assert_eq!(role.p90, Some(225_000));
    // 1 リクエストだけなら、どちらもそのリクエストの段。段 40（1,000k 以上）の下の端は 1,000k。
    let role = &summarize(&[main("a", 1_200_000, &[(40, 1, 5)])], &sessions).roles[0];
    assert_eq!(role.median, Some(1_000_000));
    assert_eq!(role.p90, Some(1_000_000));
    // 2 リクエストなら、中央は下のリクエスト（1 番目）、上から 1 割は上のリクエスト（2 番目）。
    let role = &summarize(&[main("a", 60_000, &[(0, 1, 5), (2, 1, 5)])], &sessions).roles[0];
    assert_eq!(role.median, Some(0));
    assert_eq!(role.p90, Some(50_000));
    // 段は、行に並んだ順でなく番号の順に見る。
    let role = &summarize(&[main("a", 60_000, &[(2, 1, 5), (0, 2, 5)])], &sessions).roles[0];
    assert_eq!(role.median, Some(0));
    assert_eq!(role.p90, Some(50_000));
}

#[test]
fn 同じ時の行は_数を足し_最大の_total_input_tokens_は大きい方_段は番号ごとに足す() {
    let sessions = [session("a", &[("tpm.role", "se"), ("tpm.key", "t-1")])];
    let rows = [
        main("a", 61_000, &[(1, 1, 500), (2, 2, 1_000)]),
        main("a", 230_000, &[(2, 1, 300), (9, 2, 700)]),
        main("a", 40_000, &[(1, 1, 100)]),
    ];
    let summary = summarize(&rows, &sessions);
    assert_eq!(summary.total.sessions, 1);
    assert_eq!(summary.total.api_request_count, 7);
    assert_eq!(summary.total.cost, 2_600);
    let role = &summary.roles[0];
    assert_eq!(
        (role.sessions, role.api_request_count, role.cost),
        (1, 7, 2_600)
    );
    assert_eq!(role.peak_total_input_tokens, 230_000);
    // 段 1 に 2・段 2 に 3・段 9 に 2。4 番目は段 2、7 番目は段 9。
    assert_eq!(role.median, Some(50_000));
    assert_eq!(role.p90, Some(225_000));
    assert_eq!(summary.subjects[0].peak_total_input_tokens, 230_000);
}

#[test]
fn 二十万を越えたリクエストは_段_8_からのリクエストの数と額() {
    let sessions = [session("a", &[("tpm.role", "se")])];
    // 段 7（175k〜200k）は越えていない。段 8（200k〜）から。
    let rows = [main(
        "a",
        990_000,
        &[(0, 5, 50), (7, 2, 200), (8, 1, 300), (39, 2, 450)],
    )];
    let role = &summarize(&rows, &sessions).roles[0];
    assert_eq!((role.bucket_requests, role.over_requests), (10, 3));
    assert_eq!((role.bucket_cost, role.over_cost), (1_000, 750));
    // 0〜40 の外の段は数えない。
    let role = &summarize(
        &[main("a", 10, &[(41, 3, 30), (-1, 1, 10), (0, 1, 5)])],
        &sessions,
    )
    .roles[0];
    assert_eq!((role.bucket_requests, role.over_requests), (1, 0));
    assert_eq!(role.median, Some(0));
}

#[test]
fn main_と_subagent_を分け_total_input_tokens_の数は_main_だけで出す() {
    let sessions = [session("a", &[("tpm.role", "se"), ("tpm.key", "t-1")])];
    let rows = [
        main("a", 120_000, &[(4, 2, 2_000)]),
        // subagent は短い文脈で多くリクエストを送る。混ぜると、中央は段 0 になる。
        helper("a", 900_000, &[(0, 8, 800), (36, 1, 200)]),
    ];
    let summary = summarize(&rows, &sessions);
    assert_eq!(
        summary.total,
        Total {
            sessions: 1,
            api_request_count: 11,
            cost: 3_000,
            helper_requests: 9,
            helper_cost: 1_000,
        }
    );
    let role = &summary.roles[0];
    assert_eq!(
        (role.api_request_count, role.cost, role.helper_cost),
        (2, 2_000, 1_000)
    );
    assert_eq!(role.median, Some(100_000));
    assert_eq!(role.p90, Some(100_000));
    assert_eq!(role.peak_total_input_tokens, 120_000);
    assert_eq!((role.bucket_requests, role.over_requests), (2, 0));
    // 課題ごとのリクエストの数と額は計。最大の total input tokens は main だけ。
    let subject = &summary.subjects[0];
    assert_eq!((subject.api_request_count, subject.cost), (11, 3_000));
    assert_eq!(subject.peak_total_input_tokens, 120_000);

    // subagent のリクエストだけの役割は、total input tokens の数が無い。
    let summary = summarize(&[helper("a", 30_000, &[(1, 4, 400)])], &sessions);
    let role = &summary.roles[0];
    assert_eq!(
        (role.sessions, role.api_request_count, role.cost),
        (1, 0, 0)
    );
    assert_eq!(
        (role.median, role.p90, role.peak_total_input_tokens),
        (None, None, 0)
    );
    assert_eq!(role.helper_cost, 400);
}

#[test]
fn 役割と課題はラベルで分け_課題は_tpm_subject_を先に見て_額の大きい順に並べる() {
    let sessions = [
        session(
            "se1",
            &[
                ("tpm.role", "se"),
                ("tpm.subject", "t-new"),
                ("tpm.key", "t-old"),
            ],
        ),
        session("se2", &[("tpm.role", "se"), ("tpm.key", "t-key")]),
        session("tpm", &[("tpm.role", "tpm")]),
        session("pm", &[]),
    ];
    let rows = [
        main("se1", 10, &[(0, 1, 100)]),
        main("se2", 10, &[(0, 1, 200)]),
        main("tpm", 10, &[(0, 1, 5_000)]),
        main("pm", 10, &[(0, 1, 10)]),
        // sessions に無いセッションの行は、役割も課題も「無し」。
        main("gone", 10, &[(0, 1, 20)]),
    ];
    let summary = summarize(&rows, &sessions);
    assert_eq!(summary.total.sessions, 5);
    let roles: Vec<(Option<&str>, usize, i64)> = summary
        .roles
        .iter()
        .map(|r| (r.name.as_deref(), r.sessions, r.cost))
        .collect();
    assert_eq!(
        roles,
        [(Some("tpm"), 1, 5_000), (Some("se"), 2, 300), (None, 2, 30)]
    );
    let subjects: Vec<(Option<&str>, usize, i64)> = summary
        .subjects
        .iter()
        .map(|s| (s.name.as_deref(), s.sessions, s.cost))
        .collect();
    assert_eq!(
        subjects,
        [
            (None, 3, 5_030),
            (Some("t-key"), 1, 200),
            (Some("t-new"), 1, 100),
        ]
    );
}

#[test]
fn 額が同じなら_名の順で_無しを後ろに() {
    let sessions = [
        session("b", &[("tpm.role", "b"), ("tpm.key", "k-b")]),
        session("a", &[("tpm.role", "a"), ("tpm.key", "k-a")]),
        session("n", &[]),
    ];
    let rows = [
        main("n", 10, &[(0, 1, 100)]),
        main("b", 10, &[(0, 1, 100)]),
        main("a", 10, &[(0, 1, 100)]),
    ];
    let summary = summarize(&rows, &sessions);
    let roles: Vec<Option<&str>> = summary.roles.iter().map(|r| r.name.as_deref()).collect();
    assert_eq!(roles, [Some("a"), Some("b"), None]);
    let subjects: Vec<Option<&str>> = summary.subjects.iter().map(|s| s.name.as_deref()).collect();
    assert_eq!(subjects, [Some("k-a"), Some("k-b"), None]);
}

fn at(row: Row, to_at: i64) -> Row {
    Row {
        from_at: to_at,
        to_at,
        ..row
    }
}

#[test]
fn 時ごとの最大の_total_input_tokens_は_main_のリクエストの大きい方を時の順に() {
    const H: i64 = 3_600_000;
    let rows = [
        at(main("a", 120_000, &[(4, 1, 1)]), 3 * H + 1),
        at(main("a", 61_000, &[(2, 1, 1)]), H + 10),
        at(main("a", 230_000, &[(9, 1, 1)]), H + 2_000),
        // subagent のリクエストは数えない（その時に main の API リクエストが無ければ、その時は入れない）。
        at(helper("a", 900_000, &[(36, 1, 1)]), H + 5),
        at(helper("a", 900_000, &[(36, 1, 1)]), 2 * H + 5),
    ];
    assert_eq!(context_by_hour(&rows), [(H, 230_000), (3 * H, 120_000)]);
    assert!(context_by_hour(&[]).is_empty());
}

#[test]
fn 時ごとの額は_セッションごとに_main_と_subagent_を足し_時の順に() {
    const H: i64 = 3_600_000;
    let rows = [
        at(main("a", 0, &[(0, 1, 30)]), 3 * H + 1),
        at(main("a", 0, &[(0, 1, 10)]), H + 10),
        // 同じ時の main と subagent は足す。
        at(helper("a", 0, &[(0, 1, 5)]), H + 3_599_999),
        // 時の境ちょうどの行は、次の時。
        at(main("a", 0, &[(0, 1, 7)]), 2 * H),
        at(helper("b", 0, &[(0, 2, 4)]), H),
    ];
    let hours = cost_by_hour(&rows);
    assert_eq!(hours.len(), 2);
    assert_eq!(hours["a"], [(H, 15), (2 * H, 7), (3 * H, 30)]);
    assert_eq!(hours["b"], [(H, 4)]);
    assert!(cost_by_hour(&[]).is_empty());
    // 全体の時ごとの数。行の無い時は入れない。
    let hour = |at, api_request_count, cost| Hour {
        at,
        total: Cell {
            api_request_count,
            cost,
        },
    };
    assert_eq!(
        by_hour(&rows),
        [hour(H, 4, 19), hour(2 * H, 1, 7), hour(3 * H, 1, 30)]
    );
    assert!(by_hour(&[]).is_empty());
}

// --- model と役割ごとの行列 ---

/// model と agent type を決めた 1 行（段は 0 に、リクエストの数と額をみな入れる）。
fn of(
    session_id: &str,
    model: &str,
    agent: Option<&str>,
    api_request_count: i64,
    cost: i64,
) -> Row {
    Row {
        model: model.to_owned(),
        agent: agent.map(str::to_owned),
        ..main(session_id, 0, &[(0, api_request_count, cost)])
    }
}

fn cell(api_request_count: i64, cost: i64) -> Option<Cell> {
    Some(Cell {
        api_request_count,
        cost,
    })
}

fn no_efforts() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn 行が無ければ_行列は空() {
    assert_eq!(by_model(&[], &[], &no_efforts()), Matrix::default());
    let sessions = [session("a", &[("tpm.role", "se")])];
    assert_eq!(by_model(&[], &sessions, &no_efforts()), Matrix::default());
}

#[test]
fn 列は_model_の額の大きい順で_同じなら名の順_行と升と計を出す() {
    const OPUS: &str = "claude-opus-5-5";
    const FABLE: &str = "claude-fable-5-2";
    const HAIKU: &str = "claude-haiku-5-5";
    let sessions = [
        session("a", &[("tpm.role", "se")]),
        session("b", &[("tpm.role", "tpm")]),
        session("c", &[]),
    ];
    let rows = [
        of("a", OPUS, None, 3, 300),
        of("a", FABLE, None, 2, 400),
        of("b", OPUS, None, 1, 500),
        of("c", HAIKU, None, 1, 100),
        // subagent は、種類ごとに 1 行。役割（a と b）では分けない。
        of("a", OPUS, Some("general-purpose"), 4, 40),
        of("b", OPUS, Some("general-purpose"), 1, 10),
        of("a", HAIKU, Some("Explore"), 5, 5),
    ];
    let matrix = by_model(&rows, &sessions, &no_efforts());
    // 列の計: opus 850・fable 400・haiku 105。
    assert_eq!(
        matrix.models,
        vec![
            (
                OPUS.to_owned(),
                Cell {
                    api_request_count: 9,
                    cost: 850
                }
            ),
            (
                FABLE.to_owned(),
                Cell {
                    api_request_count: 2,
                    cost: 400
                }
            ),
            (
                HAIKU.to_owned(),
                Cell {
                    api_request_count: 6,
                    cost: 105
                }
            ),
        ]
    );
    // 上の組は、役割ごとの表と同じ並び（main の額: se 700・tpm 500・無し 100）。
    let roles: Vec<_> = matrix
        .roles
        .iter()
        .map(|r| (r.name.as_deref(), r.cells.clone(), r.total))
        .collect();
    assert_eq!(
        roles,
        vec![
            (
                Some("se"),
                vec![cell(3, 300), cell(2, 400), None],
                Cell {
                    api_request_count: 5,
                    cost: 700
                }
            ),
            (
                Some("tpm"),
                vec![cell(1, 500), None, None],
                Cell {
                    api_request_count: 1,
                    cost: 500
                }
            ),
            (
                None,
                vec![None, None, cell(1, 100)],
                Cell {
                    api_request_count: 1,
                    cost: 100
                }
            ),
        ]
    );
    // 下の組は、agent type ごと（額の大きい順）。
    let helpers: Vec<_> = matrix
        .helpers
        .iter()
        .map(|r| (r.name.as_deref(), r.cells.clone(), r.total, r.efforts.len()))
        .collect();
    assert_eq!(
        helpers,
        vec![
            (
                Some("general-purpose"),
                vec![cell(5, 50), None, None],
                Cell {
                    api_request_count: 5,
                    cost: 50
                },
                0
            ),
            (
                Some("Explore"),
                vec![None, None, cell(5, 5)],
                Cell {
                    api_request_count: 5,
                    cost: 5
                },
                0
            ),
        ]
    );
    assert_eq!(
        matrix.total,
        Cell {
            api_request_count: 17,
            cost: 1_355
        }
    );
}

#[test]
fn 列の額が同じなら_model_の名の順_subagent_の額が同じなら種類の名の順() {
    let sessions = [session("a", &[("tpm.role", "se")])];
    let rows = [
        of("a", "m-b", None, 1, 100),
        of("a", "m-a", None, 1, 100),
        of("a", "m-a", Some("z"), 1, 7),
        of("a", "m-a", Some("y"), 1, 7),
    ];
    let matrix = by_model(&rows, &sessions, &no_efforts());
    let models: Vec<_> = matrix.models.iter().map(|(m, _)| m.as_str()).collect();
    assert_eq!(models, ["m-a", "m-b"]);
    let helpers: Vec<_> = matrix.helpers.iter().map(|r| r.name.as_deref()).collect();
    assert_eq!(helpers, [Some("y"), Some("z")]);
}

#[test]
fn 同じセッション_同じ時_同じ_model_の行は足す() {
    let sessions = [session("a", &[("tpm.role", "se")])];
    let rows = [of("a", "m", None, 3, 300), of("a", "m", None, 2, 200)];
    let matrix = by_model(&rows, &sessions, &no_efforts());
    assert_eq!(matrix.roles.len(), 1);
    assert_eq!(matrix.roles[0].cells, vec![cell(5, 500)]);
    assert_eq!(
        matrix.models,
        vec![(
            "m".to_owned(),
            Cell {
                api_request_count: 5,
                cost: 500
            }
        )]
    );
}

#[test]
fn 段は全体の額に対する比で_10_以上は_3_1_以上は_2_0_より大きければ_1() {
    assert_eq!(heat(1_000, 10_000), Some(3));
    assert_eq!(heat(999, 10_000), Some(2));
    assert_eq!(heat(100, 10_000), Some(2));
    assert_eq!(heat(99, 10_000), Some(1));
    assert_eq!(heat(1, 10_000), Some(1));
    assert_eq!(heat(0, 10_000), None);
    assert_eq!(heat(10_000, 10_000), Some(3));
    // 全体の額が 0（額 0 でリクエストだけ在る期間）なら、どの升も段なし。
    assert_eq!(heat(0, 0), None);
    // 大きな額でも溢れない。
    assert_eq!(heat(i64::MAX / 2, i64::MAX), Some(3));
}

#[test]
fn effort_は_行の_main_のリクエストを持つセッションを_effort_ごとに数え_多い順_同じなら名の順() {
    let sessions = [
        session("a", &[("tpm.role", "se")]),
        session("b", &[("tpm.role", "se")]),
        session("c", &[("tpm.role", "se")]),
        session("d", &[("tpm.role", "se")]),
        session("e", &[("tpm.role", "tpm")]),
    ];
    let rows = [
        of("a", "m", None, 1, 1),
        // 同じセッションの行が 2 つでも、セッションは 1 つ。
        of("a", "m2", None, 1, 1),
        of("b", "m", None, 1, 1),
        of("c", "m", None, 1, 1),
        // effort の分からないセッション（d）は数えない。
        of("d", "m", None, 1, 1),
        // subagent のリクエストだけのセッション（e）は、上の組の行を持たない。
        of("e", "m", Some("Explore"), 1, 1),
    ];
    let efforts: HashMap<String, String> = [
        ("a", "medium"),
        ("b", "low"),
        ("c", "medium"),
        ("e", "high"),
    ]
    .into_iter()
    .map(|(id, e)| (id.to_owned(), e.to_owned()))
    .collect();
    let matrix = by_model(&rows, &sessions, &efforts);
    assert_eq!(matrix.roles.len(), 1);
    assert_eq!(
        matrix.roles[0].efforts,
        vec![("medium".to_owned(), 2), ("low".to_owned(), 1)]
    );
    // 行のセッションの数は、effort の分からないセッション（d）も入れる（画面が、数えたセッションが足りないと分かるように）。
    assert_eq!(matrix.roles[0].sessions, 4);
    assert_eq!(matrix.helpers[0].sessions, 0);
    // 下の組は effort を持たない。
    assert!(matrix.helpers.iter().all(|r| r.efforts.is_empty()));

    // セッションの数が同じなら、名の順。
    let tie: HashMap<String, String> = [("a", "medium"), ("b", "high")]
        .into_iter()
        .map(|(id, e)| (id.to_owned(), e.to_owned()))
        .collect();
    let matrix = by_model(&rows[..3], &sessions, &tie);
    assert_eq!(
        matrix.roles[0].efforts,
        vec![("high".to_owned(), 1), ("medium".to_owned(), 1)]
    );
}

#[test]
fn 行列の_effort_は_行に記録された値を先に使い_無い行だけ最新の値で補う() {
    let sessions = [session("a", &[]), session("b", &[])];
    let set = |row: Row, effort: &str| Row {
        effort: Some(effort.to_owned()),
        ..row
    };
    let latest: HashMap<String, String> = ["a", "b"]
        .map(|id| (id.to_owned(), "low".to_owned()))
        .into();
    let rows = [
        // 途中で替えたセッションは、どちらにも数える。最新の値は使わない。
        set(of("a", "m", None, 1, 1), "high"),
        set(of("a", "m", None, 1, 1), "xhigh"),
        of("b", "m", None, 1, 1),
        // subagent の行の値は、役割の行に入れない。
        set(of("b", "m", Some("Explore"), 1, 1), "max"),
    ];
    let matrix = by_model(&rows, &sessions, &latest);
    let efforts = ["high", "low", "xhigh"].map(|effort| (effort.to_owned(), 1));
    assert_eq!(matrix.roles[0].efforts, efforts);
    assert_eq!(matrix.roles[0].sessions, 2);
}

#[test]
fn effort_ごとの数は_行の値だけで分け_main_と_subagent_を足し_額の大きい順に並べる() {
    let row = |id: &str, agent, effort: Option<&str>, cost, tokens: (i64, i64)| Row {
        effort: effort.map(str::to_owned),
        total_input_tokens: tokens.0,
        output_tokens: tokens.1,
        ..of(id, "m", agent, 2, cost)
    };
    let rows = [
        row("a", None, Some("high"), 5, (100, 10)),
        row("a", Some("Explore"), Some("high"), 6, (50, 5)),
        row("a", None, Some("low"), 20, (1, 1)),
        row("b", None, Some("high"), 0, (7, 7)),
        // 額が同じなら名の順で、記録の無い物は後ろ。
        row("b", None, None, 20, (3, 4)),
    ];
    let line = |name: Option<&str>, sessions, requests, cost, tokens: (i64, i64)| Effort {
        name: name.map(str::to_owned),
        sessions,
        api_request_count: requests,
        cost,
        total_input_tokens: tokens.0,
        output_tokens: tokens.1,
    };
    assert_eq!(
        by_effort(&rows),
        [
            line(Some("low"), 1, 2, 20, (1, 1)),
            line(None, 1, 2, 20, (3, 4)),
            line(Some("high"), 2, 6, 11, (157, 22)),
        ]
    );
}

#[test]
fn cli_で絞ると_分からない行は_すべてにだけ入る() {
    let of_cli = |id: &str, cli: Option<&str>| Session {
        cli: cli.map(str::to_owned),
        ..session(id, &[])
    };
    let sessions = [
        of_cli("a", Some("codex")),
        of_cli("b", Some("claude")),
        of_cli("c", Some("claude")),
        of_cli("d", None),
    ];
    // z は、セッションの並びに無い。
    let all = ["a", "b", "b", "c", "d", "z"].map(|id| of(id, "m", None, 1, 1));
    let picked = |cli| {
        let mut rows = all.to_vec();
        let clis = pick_cli(&mut rows, &sessions, cli);
        let known: Vec<_> = clis
            .known
            .into_iter()
            .map(|c| (c.value, c.sessions))
            .collect();
        // 候補と、分からない行の数は、絞っても替わらない。
        assert_eq!(
            known,
            [
                ("claude".to_owned(), Some(2)),
                ("codex".to_owned(), Some(1))
            ]
        );
        assert_eq!(clis.unknown, 2);
        rows.len()
    };
    let counts = [None, Some("claude"), Some("codex"), Some("other")].map(picked);
    assert_eq!(counts, [6, 3, 1, 0]);
}

#[test]
fn 額が_0_でも_リクエストの在る升は出す() {
    let sessions = [session("a", &[("tpm.role", "se")])];
    let matrix = by_model(&[of("a", "m", None, 2, 0)], &sessions, &no_efforts());
    assert_eq!(matrix.roles[0].cells, vec![cell(2, 0)]);
    assert_eq!(
        matrix.total,
        Cell {
            api_request_count: 2,
            cost: 0
        }
    );
}

#[test]
fn 図の区切りは_期間の長さで選び_日本の日の境に揃え_行の無い所は_0_にする() {
    const H: i64 = 3_600_000;
    // 日本の時刻の 2026-11-23 0 時。
    let midnight = 1_795_359_600_000;
    let hour = |at, cost| Hour {
        at,
        total: Cell {
            api_request_count: 1,
            cost,
        },
    };
    let spans = |from: i64, to: i64, hours: &[Hour]| -> Vec<(i64, i64, i64)> {
        spans(Window { from, to }, hours)
            .iter()
            .map(|s| ((s.from - midnight) / H, (s.to - midnight) / H, s.total.cost))
            .collect()
    };
    // 3 日までは、時ごと。
    assert_eq!(
        spans(midnight, midnight + 3 * H, &[hour(midnight + H, 7)]),
        [(0, 1, 0), (1, 2, 7), (2, 3, 0)]
    );
    // 14 日までは、6 時間ごと。端の区切りは、期間で切る。
    let week = spans(
        midnight - 2 * H,
        midnight + 7 * 24 * H,
        &[
            hour(midnight - H, 1),
            hour(midnight, 2),
            hour(midnight + 5 * H, 3),
            hour(midnight + 6 * H, 4),
        ],
    );
    assert_eq!(week.len(), 29);
    assert_eq!(week[..3], [(-2, 0, 1), (0, 6, 5), (6, 12, 4)]);
    // それより長ければ、日ごと。
    let month = spans(
        midnight,
        midnight + 31 * 24 * H,
        &[hour(midnight + 25 * H, 9)],
    );
    assert_eq!(month.len(), 31);
    assert_eq!(month[1], (24, 48, 9));
}

#[test]
fn 時ごとの最大の_total_input_tokens_は_main_のリクエストの大きい方() {
    const H: i64 = 3_600_000;
    let at = |row: Row, to_at| Row { to_at, ..row };
    let rows = [
        at(main("a", 120_000, &[]), 3 * H + 1),
        at(main("a", 61_000, &[]), H + 10),
        at(main("a", 230_000, &[]), 2 * H - 1),
        // subagent のリクエストは数えない。
        at(helper("a", 900_000, &[]), H + 5),
        at(helper("a", 900_000, &[]), 2 * H + 5),
    ];
    let peaks: Vec<_> = peaks(&rows).iter().map(|p| (p.at / H, p.tokens)).collect();
    assert_eq!(peaks, [(1, 230_000), (3, 120_000)]);
}
