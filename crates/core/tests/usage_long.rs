//! 長い入力の割増（記録の段から数える）。数はみな作り物。
use lightboard_core::usage::long::{Long, Model, Payer, summarize, threshold};
use lightboard_core::usage::summary::{Bucket, Row, Session};

fn session(id: &str, role: &str, subject: Option<&str>, cli: &str) -> Session {
    let mut labels = vec![("tpm.role".to_owned(), role.to_owned())];
    labels.extend(subject.map(|s| ("tpm.subject".to_owned(), s.to_owned())));
    Session {
        id: id.to_owned(),
        labels: labels.into_iter().collect(),
        cli: Some(cli.to_owned()),
    }
}

/// 行（段は「段・数・額」）。
fn row(
    session: &str,
    model: &str,
    agent: Option<&str>,
    peak: i64,
    buckets: &[(i32, i64, i64)],
) -> Row {
    Row {
        session_id: session.to_owned(),
        from_at: 0,
        to_at: 0,
        model: model.to_owned(),
        agent: agent.map(str::to_owned),
        effort: None,
        api_request_count: buckets.iter().map(|b| b.1).sum(),
        cost: buckets.iter().map(|b| b.2).sum(),
        total_input_tokens: 0,
        output_tokens: 0,
        peak_total_input_tokens: peak,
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

#[test]
fn model_の名は_同じ名か日付の付いた名だけに当てる() {
    assert_eq!(
        threshold("claude-haiku-5-5").map(|t| t.tokens),
        Some(Some(100_000))
    );
    assert_eq!(
        threshold("claude-haiku-5-5-20261001").map(|t| t.tokens),
        Some(Some(100_000))
    );
    assert_eq!(
        threshold("gpt-6.3-astra").map(|t| t.tokens),
        Some(Some(272_000))
    );
    // 名の続く別の model には当てない。
    for other in [
        "gpt-6.3-astra-mini",
        "claude-haiku-5-5x",
        "claude-haiku-5",
        "gpt-6.3-astra-",
        "claude-haiku-5-5-v2",
    ] {
        assert_eq!(threshold(other), None, "{other}");
    }
    // 割増の無い model は、表に在って境が無い（「分からない」ではない）。
    assert_eq!(threshold("claude-opus-5-5").map(|t| t.tokens), Some(None));
}

#[test]
fn 越えた回は段の端で数え_余分は越えた段の額の_5_分の_4() {
    let sessions = [session("s1", "software-engineer", Some("K-1"), "claude")];
    let rows = [
        // 段 3（75k〜100k）は越えない。段 4 から越える。
        row(
            "s1",
            "claude-haiku-5-5",
            Some("Explore"),
            130_000,
            &[(3, 10, 1_000), (4, 3, 5_000), (5, 1, 5_000)],
        ),
    ];
    let long = summarize(&rows, &sessions);
    let haiku = &long.models[0];
    assert_eq!(
        (
            haiku.requests,
            haiku.over,
            haiku.straddle,
            haiku.extra,
            haiku.peak
        ),
        (14, 4, 0, Some(8_000), 130_000)
    );
    assert_eq!(haiku.near(), None);
    assert_eq!(
        long.payers,
        [Payer {
            agent: Some("Explore".to_owned()),
            name: Some("software-engineer".to_owned()),
            cli: None,
            extra: 8_000,
            over: 4
        }]
    );
    assert_eq!(long.subjects[0].name.as_deref(), Some("K-1"));
}

#[test]
fn 倍の違う_model_は余分を出さず_またぐ段と_あと_nk_を出す() {
    let sessions = [session("s2", "staff-engineer", None, "codex")];
    let rows = [row(
        "s2",
        "gpt-6.3-astra",
        None,
        250_000,
        &[(9, 5, 900), (10, 2, 500)],
    )];
    let long = summarize(&rows, &sessions);
    let astra = &long.models[0];
    assert_eq!((astra.over, astra.straddle, astra.extra), (0, 2, None));
    // 最大 250k は、境 272k の手前 1 段の内。
    assert_eq!(astra.near(), Some(22_000));
    assert!(long.payers.is_empty());
    assert_eq!(
        long.plain,
        [Payer {
            agent: None,
            name: Some("staff-engineer".to_owned()),
            cli: Some("codex".to_owned()),
            extra: 0,
            over: 0
        }]
    );
}

#[test]
fn 表に無い_model_は数えず_名を挙げ_割増の無い_model_は挙げない() {
    let sessions = [session("s3", "tpm", None, "claude")];
    let rows = [
        row("s3", "claude-opus-5-5", None, 300_000, &[(12, 4, 9_000)]),
        row("s3", "some-new-model", None, 300_000, &[(12, 2, 9_000)]),
    ];
    let long = summarize(&rows, &sessions);
    assert_eq!(
        long,
        Long {
            unknown: vec!["some-new-model".to_owned()],
            ..Long::default()
        }
    );
}

#[test]
fn 束ねは余分の大きい順に_4_つまでと_そのほか_課題は_3_つまで() {
    let roles = ["a", "b", "c", "d", "e", "f"];
    let sessions: Vec<Session> = roles
        .iter()
        .map(|r| session(r, r, Some(&format!("T-{r}")), "claude"))
        .collect();
    // 額は役割ごとに別の値（並びが決まるように）。
    let rows: Vec<Row> = roles
        .iter()
        .enumerate()
        .map(|(n, r)| {
            row(
                r,
                "claude-haiku-5-5",
                Some("Explore"),
                120_000,
                &[(4, 1, 1_000 * (n as i64 + 1))],
            )
        })
        .collect();
    let long = summarize(&rows, &sessions);
    let names: Vec<_> = long
        .payers
        .iter()
        .map(|p| p.name.as_deref().unwrap())
        .collect();
    assert_eq!(names, ["f", "e", "d", "c"]);
    // 残り 2 つ（b: 2,000 × 4/5・a: 1,000 × 4/5）の計。
    assert_eq!(
        long.rest,
        Some(Payer {
            extra: 1_600 + 800,
            over: 2,
            ..Payer::default()
        })
    );
    let subjects: Vec<_> = long
        .subjects
        .iter()
        .map(|p| p.name.as_deref().unwrap())
        .collect();
    assert_eq!(subjects, ["T-f", "T-e", "T-d"]);
}

#[test]
fn 答えは_json_で往復しても同じ() {
    let long = Long {
        models: vec![Model {
            model: "claude-haiku-5-5".to_owned(),
            threshold: 100_000,
            terms: "usage-long-terms-haiku".to_owned(),
            requests: 3,
            over: 1,
            straddle: 0,
            extra: Some(40),
            extra_partial: false,
            peak: 120_000,
        }],
        unknown: vec!["x".to_owned()],
        banded: true,
        ..Long::default()
    };
    let json = serde_json::to_string(&long).unwrap();
    assert_eq!(serde_json::from_str::<Long>(&json).unwrap(), long);
}

/// 送り手が数えた欄を付けた行。
fn counted(mut row: Row, requests: i64, extra: i64, threshold: Option<i64>) -> Row {
    row.long = Some(lightboard_core::usage::summary::LongCount { requests, extra });
    row.long_threshold = threshold;
    row
}

#[test]
fn 欄の在る行は欄で_無い行は段で数え_混ざっても二重にも抜けにもしない() {
    let sessions = [session("s1", "software-engineer", Some("K-1"), "claude")];
    // 欄の在る行: 段では 2 回越えて見えても、欄の 3 回と余分 7,000 を使う。
    let new = counted(
        row(
            "s1",
            "claude-haiku-5-5",
            Some("Explore"),
            140_000,
            &[(4, 2, 5_000)],
        ),
        3,
        7_000,
        Some(100_000),
    );
    // 欄の無い前の行: 段から 1 回・余分 4,000（5,000 × 4/5）。
    let old = row(
        "s1",
        "claude-haiku-5-5",
        Some("Explore"),
        110_000,
        &[(4, 1, 5_000)],
    );
    let long = summarize(&[new.clone(), old.clone()], &sessions);
    let haiku = &long.models[0];
    assert_eq!(
        (haiku.requests, haiku.over, haiku.extra),
        (3, 4, Some(11_000))
    );
    assert!(long.banded);
    // 欄の在る行だけなら、段から数えた行は無い。
    let only_new = summarize(&[new], &sessions);
    assert_eq!(
        (only_new.models[0].over, only_new.models[0].extra),
        (3, Some(7_000))
    );
    assert!(!only_new.banded);
    // 片方の欄だけの行は、欄の無い行として段から数える。
    let mut half = old;
    half.long_threshold = Some(100_000);
    let long = summarize(&[half], &sessions);
    assert_eq!(
        (long.models[0].over, long.models[0].extra),
        (1, Some(4_000))
    );
    assert!(long.banded);
}

#[test]
fn 境は欄の値を先に使い_欄の在る倍の違う_model_も余分を出す() {
    let sessions = [session("s2", "staff-engineer", None, "codex")];
    // 欄の境（280k）が、表の境（272k）より先。
    let new = counted(
        row("s2", "gpt-6.3-astra", None, 290_000, &[(11, 2, 900)]),
        2,
        600,
        Some(280_000),
    );
    let long = summarize(std::slice::from_ref(&new), &sessions);
    let astra = &long.models[0];
    assert_eq!(
        (
            astra.threshold,
            astra.over,
            astra.extra,
            astra.extra_partial
        ),
        (280_000, 2, Some(600), false)
    );
    assert_eq!(long.payers.len(), 1);
    // 欄の無い行も混ざると、余分は欄の在る行の分だけ（一部だけと分かる）。
    let old = row("s2", "gpt-6.3-astra", None, 290_000, &[(11, 1, 400)]);
    let long = summarize(&[new, old], &sessions);
    let astra = &long.models[0];
    assert_eq!(
        (astra.over, astra.extra, astra.extra_partial),
        (3, Some(600), true)
    );
    assert_eq!(long.plain.len(), 1);
}

#[test]
fn 表に無い_model_でも_欄と境の在る行は数える() {
    let sessions = [session("s3", "tpm", None, "claude")];
    let new = counted(
        row("s3", "claude-new-6-0", None, 210_000, &[(8, 1, 100)]),
        1,
        50,
        Some(200_000),
    );
    let long = summarize(&[new], &sessions);
    assert_eq!(long.models[0].model, "claude-new-6-0");
    assert_eq!(
        (long.models[0].threshold, long.models[0].extra),
        (200_000, Some(50))
    );
    assert!(long.unknown.is_empty());
}

#[test]
fn 送り手が境を付けずに数えた行は_割増の無い_model_で_分からないにも入れない() {
    let sessions = [session("s4", "tpm", None, "claude")];
    // 表に無い model でも、送り手が欄を 0 と 0 で送り境を付けなければ、割増の無い model と分かっている。
    let known = counted(
        row("s4", "claude-new-6-0", None, 300_000, &[(12, 3, 900)]),
        0,
        0,
        None,
    );
    let long = summarize(&[known], &sessions);
    assert_eq!(long, Long::default());
}

const HOUR: i64 = 3_600_000;

/// 時を替えた行。
fn at(mut row: Row, hour: i64) -> Row {
    row.from_at = hour * HOUR;
    row.to_at = hour * HOUR + 1_000;
    row
}

#[test]
fn パネルの境の線は_境の在る_model_の側にだけ引き_赤い時は欄か越えたと数える段で決める() {
    use lightboard_core::usage::long::{Line, panel};
    use lightboard_core::usage::summary::Peak;
    let rows = [
        // main は割増の無い model（線を引かない）。
        at(
            row("s", "claude-opus-5-6", None, 400_000, &[(16, 2, 100)]),
            1,
        ),
        // subagent の Haiku: 欄の在る行（時 1 は 1 回越え）・欄の無い前の行（時 2 は越えたと数える段・時 3 はまたぐ段だけ）。
        at(
            counted(
                row(
                    "s",
                    "claude-haiku-5-5",
                    Some("Explore"),
                    120_000,
                    &[(4, 1, 10)],
                ),
                1,
                8,
                Some(100_000),
            ),
            1,
        ),
        at(
            row(
                "s",
                "claude-haiku-5-5",
                Some("Explore"),
                110_000,
                &[(4, 1, 10)],
            ),
            2,
        ),
        at(
            row(
                "s",
                "claude-haiku-5-5",
                Some("Explore"),
                90_000,
                &[(3, 1, 10)],
            ),
            3,
        ),
        // 送り手が境を付けずに数えた subagent の行は、図に入れない。
        at(
            counted(
                row(
                    "s",
                    "claude-sonnet-5-6",
                    Some("Plan"),
                    500_000,
                    &[(20, 1, 10)],
                ),
                0,
                0,
                None,
            ),
            4,
        ),
    ];
    let long = panel(&rows);
    assert_eq!(long.main_line, None);
    assert!(long.main_hours.is_empty());
    assert_eq!(
        long.helper_line,
        Some(Line {
            model: "claude-haiku-5-5".to_owned(),
            tokens: 100_000,
            terms: "usage-long-terms-haiku".to_owned(),
        })
    );
    assert_eq!(long.helper_hours, vec![HOUR, 2 * HOUR]);
    let peaks: Vec<Peak> = [(1, 120_000), (2, 110_000), (3, 90_000)]
        .map(|(h, tokens)| Peak {
            at: h * HOUR,
            tokens,
        })
        .into();
    assert_eq!(long.helper, peaks);
    // main が Codex なら、main に線を引く。欄の境が先。
    let codex = [at(
        counted(
            row("c", "gpt-6.3-astra", None, 300_000, &[(11, 1, 10)]),
            1,
            5,
            Some(280_000),
        ),
        5,
    )];
    let long = panel(&codex);
    assert_eq!(long.main_line.map(|l| l.tokens), Some(280_000));
    assert_eq!(long.main_hours, vec![5 * HOUR]);
    assert!(long.helper.is_empty());
}

#[test]
fn 欄の境は_行の順に依らず_表の値より先() {
    use lightboard_core::usage::long::panel;
    let sessions = [session("s5", "staff-engineer", None, "codex")];
    let new = at(
        counted(
            row("s5", "gpt-6.3-astra", None, 290_000, &[(11, 1, 10)]),
            1,
            5,
            Some(280_000),
        ),
        1,
    );
    let old = at(row("s5", "gpt-6.3-astra", None, 290_000, &[(11, 1, 10)]), 2);
    for rows in [[new.clone(), old.clone()], [old, new]] {
        assert_eq!(summarize(&rows, &sessions).models[0].threshold, 280_000);
        assert_eq!(panel(&rows).main_line.map(|l| l.tokens), Some(280_000));
    }
}
