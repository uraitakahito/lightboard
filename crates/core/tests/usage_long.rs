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
            peak: 120_000,
        }],
        unknown: vec!["x".to_owned()],
        ..Long::default()
    };
    let json = serde_json::to_string(&long).unwrap();
    assert_eq!(serde_json::from_str::<Long>(&json).unwrap(), long);
}
