//! 使用量の絞り込みの、ラベルの候補。
use std::collections::HashMap;

use lightboard_core::usage::labels::*;

fn labels(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn choice(value: &str, sessions: Option<usize>) -> Choice {
    Choice {
        value: value.to_owned(),
        name: value.split_once(':').unwrap().1.to_owned(),
        sessions,
    }
}

fn values(choices: &[Choice]) -> Vec<(&str, Option<usize>)> {
    choices
        .iter()
        .map(|c| (c.value.as_str(), c.sessions))
        .collect()
}

#[test]
fn 役割と課題は一覧に_起こした回の_id_は除き_ほかは欄の候補() {
    let sessions = [
        labels(&[
            ("tpm.role", "software-engineer"),
            ("tpm.subject", "t-nd3w"),
            ("tpm.key", "t-nd3w"),
            ("tpm.launch", "0f8f5700-639d-411f-b170-b4346dfcebff"),
        ]),
        labels(&[
            ("tpm.role", "staff-engineer"),
            ("tpm.subject", "t-nd3w"),
            ("tpm.key", "t-nd3w.staff"),
            ("tpm.launch", "1000ce54-d733-4d44-aa29-cc1637b8d9c7"),
        ]),
        labels(&[("tpm.role", "software-engineer"), ("project", "castlist")]),
        labels(&[]),
    ];
    let got = choices(&sessions);
    assert_eq!(
        values(&got.roles),
        [
            ("tpm.role:software-engineer", Some(2)),
            ("tpm.role:staff-engineer", Some(1)),
        ]
    );
    assert_eq!(got.roles[0].name, "software-engineer");
    assert_eq!(values(&got.subjects), [("tpm.subject:t-nd3w", Some(2))]);
    // ほかの鍵は、セッションの多い順、同じなら値の字の順（鍵も含めた字の順）。tpm.launch は無い。
    assert_eq!(
        values(&got.others),
        [
            ("project:castlist", Some(1)),
            ("tpm.key:t-nd3w", Some(1)),
            ("tpm.key:t-nd3w.staff", Some(1)),
        ]
    );
}

#[test]
fn セッションの多い順_同じ数なら字の順() {
    let a = labels(&[("tpm.subject", "t-b")]);
    let b = labels(&[("tpm.subject", "t-a")]);
    let c = labels(&[("tpm.subject", "t-c")]);
    let d = labels(&[("tpm.subject", "t-c")]);
    let got = choices([&a, &b, &c, &d]);
    assert_eq!(
        values(&got.subjects),
        [
            ("tpm.subject:t-c", Some(2)),
            ("tpm.subject:t-a", Some(1)),
            ("tpm.subject:t-b", Some(1)),
        ]
    );
    assert!(got.roles.is_empty());
    assert!(got.others.is_empty());
}

#[test]
fn 初めの役割と課題を一覧に_残りは欄に_url_の順で() {
    let got = pick(&[
        "tpm.key:t-1".to_owned(),
        "tpm.subject:t-a".to_owned(),
        "tpm.role:tpm".to_owned(),
        "tpm.role:auditor".to_owned(),
        "tpm.subject:t-b".to_owned(),
    ]);
    assert_eq!(
        got,
        Picked {
            role: Some("tpm.role:tpm".to_owned()),
            subject: Some("tpm.subject:t-a".to_owned()),
            others: vec![
                "tpm.key:t-1".to_owned(),
                "tpm.role:auditor".to_owned(),
                "tpm.subject:t-b".to_owned(),
            ],
        }
    );
    // 鍵が同じ字で始まるだけの物（tpm.roles）は、役割ではない。
    assert_eq!(
        pick(&["tpm.roles:x".to_owned()]),
        Picked {
            others: vec!["tpm.roles:x".to_owned()],
            ..Picked::default()
        }
    );
    assert_eq!(pick(&[]), Picked::default());
}

#[test]
fn 一覧に入れた値が候補に無ければ_数を付けずに足す() {
    let sessions = [labels(&[("tpm.role", "tpm")])];
    let mut got = choices(&sessions);
    got.keep(&Picked {
        role: Some("tpm.role:auditor".to_owned()),
        subject: Some("tpm.subject:t-old".to_owned()),
        others: vec!["tpm.key:t-old".to_owned()],
    });
    assert_eq!(
        values(&got.roles),
        [("tpm.role:tpm", Some(1)), ("tpm.role:auditor", None)]
    );
    assert_eq!(values(&got.subjects), [("tpm.subject:t-old", None)]);
    // 欄の値は候補に足さない（欄に字が入っているので、消えない）。
    assert!(got.others.is_empty());
    // 候補に在る値は足さない。
    got.keep(&Picked {
        role: Some("tpm.role:tpm".to_owned()),
        ..Picked::default()
    });
    assert_eq!(got.roles.len(), 2);
    assert_eq!(choice("tpm.role:tpm", Some(1)), got.roles[0]);
}
