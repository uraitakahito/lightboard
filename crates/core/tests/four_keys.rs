//! Four Keys の計算（窓・週ごと・repo ごと・取り込みの今）。
use lightboard_core::clock;
use lightboard_core::four_keys::*;
use lightboard_core::period::Window;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

fn at(iso: &str) -> i64 {
    clock::millis(OffsetDateTime::parse(iso, &Rfc3339).unwrap())
}

fn numbers(deployments: i64, failed: i64, inferred_failed: i64) -> Numbers {
    Numbers {
        deployments,
        failed,
        inferred_failed,
        ..Numbers::default()
    }
}

/// 窓の 4 週（2026-W46〜W49）の初めの字。
const MONDAYS: [&str; 4] = ["2026-11-09", "2026-11-16", "2026-11-23", "2026-11-30"];

fn repo(name: &str, weeks: [(i64, i64, i64); 4]) -> Repo {
    let total = weeks.iter().fold(Numbers::default(), |t, w| Numbers {
        deployments: t.deployments + w.0,
        failed: t.failed + w.1,
        inferred_failed: t.inferred_failed + w.2,
        ..t
    });
    Repo {
        name: name.to_owned(),
        weeks: MONDAYS
            .iter()
            .zip(weeks)
            .map(|(m, (d, f, i))| ((*m).to_owned(), numbers(d, f, i)))
            .collect(),
        total,
        levels: Levels::default(),
    }
}

const NOW: &str = "2026-12-03T21:44:33Z";

fn window_now() -> Window {
    window(at(NOW))
}

#[test]
fn 窓は_今の週を含む_4_週で_3_週前の月曜_0_時から次の月曜_0_時まで() {
    // 2026-12-03 は木曜（W49）。
    assert_eq!(
        window(at(NOW)),
        Window {
            from: at("2026-11-09T00:00:00Z"),
            to: at("2026-12-07T00:00:00Z"),
        }
    );
    // 月曜 0 時ちょうどは、その週に入る（週の境をまたぐ）。
    assert_eq!(
        window(at("2026-11-30T00:00:00Z")),
        window(at("2026-12-06T23:59:59Z"))
    );
    assert_eq!(
        window(at("2026-11-29T23:59:59Z")),
        Window {
            from: at("2026-11-02T00:00:00Z"),
            to: at("2026-11-30T00:00:00Z"),
        }
    );
    // 年をまたぐ週（2026-12-28 は 2026-W53。2027-01-03 は日曜で同じ週）。
    let w = window(at("2027-01-03T12:00:00Z"));
    assert_eq!(w.to, at("2027-01-04T00:00:00Z"));
    assert_eq!(w.to - w.from, 4 * WEEK);
    // 日本時間の月曜の朝（UTC は日曜）は、まだ前の週。
    assert_eq!(
        window(at("2026-11-30T08:59:59+09:00")).to,
        at("2026-11-30T00:00:00Z")
    );
}

#[test]
fn list_changes_の_from_は_窓の初めの_4_週前で_to_は窓のまま() {
    let w = window(at(NOW));
    assert_eq!(changes_from(w), at("2026-10-12T00:00:00Z"));
    assert_eq!(w.from - changes_from(w), 4 * WEEK);
}

#[test]
fn 週の名は_iso_の週で_年の境は_iso_の年() {
    assert_eq!(week_name(at("2026-11-30T00:00:00Z")), "2026-W49");
    assert_eq!(week_name(at("2026-12-28T00:00:00Z")), "2026-W53");
    assert_eq!(week_name(at("2024-12-30T00:00:00Z")), "2025-W01");
}

#[test]
fn 推し量りのデプロイは_既定と記した物の差で_負なら_0() {
    assert_eq!(inferred(22, 15), 7);
    assert_eq!(inferred(15, 15), 0);
    // 2 度の読みの間に記録が増えた時など。
    assert_eq!(inferred(3, 5), 0);
}

#[test]
fn 変更障害率は障害をデプロイで割り_デプロイが無ければ無い() {
    assert_eq!(rate(1, 4), Some(0.25));
    assert_eq!(rate(0, 3), Some(0.0));
    assert_eq!(rate(0, 0), None);
    assert_eq!(rate(2, 0), None);
}

#[test]
fn 中央は_奇数なら真ん中_偶数なら真ん中の_2_つの平均() {
    assert_eq!(median(vec![]), None);
    assert_eq!(median(vec![5.0]), Some(5.0));
    assert_eq!(median(vec![9.0, 1.0, 3.0]), Some(3.0));
    assert_eq!(median(vec![4.0, 1.0, 3.0, 2.0]), Some(2.5));
}

#[test]
fn 週の数は_repo_の和で_推し量りは既定と記した物の差_今の週は途中() {
    let w = window_now();
    let shown = [
        repo("o/many", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]),
        repo("o/few", [(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)]),
    ];
    let recorded = [
        repo("o/many", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]),
        // W48 は、記した物の方が多い（負の差は 0）。
        repo("o/few", [(1, 0, 0), (6, 2, 0), (0, 0, 0), (1, 0, 0)]),
    ];
    let got = weeks(w, at(NOW), &shown, Some(&recorded), None, None);
    assert_eq!(got.len(), 4);
    let names: Vec<&str> = got.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["2026-W46", "2026-W47", "2026-W48", "2026-W49"]);
    assert_eq!(got[0].monday, at("2026-11-09T00:00:00Z"));
    assert_eq!(
        got.iter().map(|s| s.deployments).collect::<Vec<_>>(),
        [13, 24, 30, 7]
    );
    assert_eq!(
        got.iter().map(|s| s.inferred).collect::<Vec<_>>(),
        [Some(2), Some(0), Some(0), Some(1)]
    );
    assert_eq!(
        got.iter().map(|s| s.failed).collect::<Vec<_>>(),
        [1, 2, 0, 1]
    );
    assert_eq!(
        got.iter().map(|s| s.inferred_failed).collect::<Vec<_>>(),
        [1, 0, 0, 1]
    );
    // 障害率は、足した障害 ÷ 足したデプロイ（repo の率の平均ではない）。
    assert_eq!(got[0].failure_rate, Some(1.0 / 13.0));
    assert_eq!(got[2].failure_rate, Some(0.0));
    assert_eq!(
        got.iter().map(|s| s.current).collect::<Vec<_>>(),
        [false, false, false, true]
    );
    // 変更と額を読めなかった週は無い。
    assert!(
        got.iter()
            .all(|s| s.lead_time.is_none() && s.cost.is_none())
    );
    // 記した物だけを出す時（差を取らない）は、推し量りが無い。
    let only = weeks(w, at(NOW), &recorded, None, None, None);
    assert!(only.iter().all(|s| s.inferred.is_none()));
    assert_eq!(only[1].deployments, 26);
}

#[test]
fn 答えに無い週と_答えに無い_repo_は_0_とする() {
    let w = window_now();
    let mut gap = repo("o/gap", [(1, 0, 0), (2, 0, 0), (3, 0, 0), (4, 0, 0)]);
    // W47 が欠けた答え。
    gap.weeks.remove(1);
    let got = weeks(w, at(NOW), &[gap.clone()], Some(&[]), None, None);
    assert_eq!(
        got.iter().map(|s| s.deployments).collect::<Vec<_>>(),
        [1, 0, 3, 4]
    );
    // 記した物だけの答えに repo が無ければ、記した物は 0（みな推し量り）。
    assert_eq!(
        got.iter().map(|s| s.inferred).collect::<Vec<_>>(),
        [Some(1), Some(0), Some(3), Some(4)]
    );
    // repo が 1 つも無くても、窓の 4 週を出す。
    let empty = weeks(w, at(NOW), &[], None, None, None);
    assert_eq!(empty.len(), 4);
    assert!(
        empty
            .iter()
            .all(|s| s.deployments == 0 && s.failure_rate.is_none())
    );
}

#[test]
fn 週のリードタイムは_その週にデプロイした変更の中央で_bot_とデプロイ前は除く() {
    let w = window_now();
    let change = |deployed: Option<&str>, hours: Option<f64>, bot: bool| Change {
        deployed_at: deployed.map(at),
        lead_time: hours,
        bot,
    };
    let changes = [
        change(Some("2026-11-09T00:00:00Z"), Some(1.0), false),
        change(Some("2026-11-15T23:59:59Z"), Some(3.0), false),
        change(Some("2026-11-12T00:00:00Z"), Some(100.0), true),
        // 週の境（月曜 0 時）は、次の週。
        change(Some("2026-11-16T00:00:00Z"), Some(8.0), false),
        change(None, None, false),
        change(Some("2026-11-30T01:00:00Z"), None, false),
        // 窓の外。
        change(Some("2026-12-07T00:00:00Z"), Some(50.0), false),
    ];
    let got = weeks(w, at(NOW), &[], None, Some(&changes), None);
    assert_eq!(
        got.iter().map(|s| s.lead_time).collect::<Vec<_>>(),
        [Some(2.0), Some(8.0), None, None]
    );
}

#[test]
fn 週の額は_行の終わりの時刻の週に足す() {
    let w = window_now();
    let cost = |to: &str, micro: i64| Cost {
        to_at: at(to),
        cost: micro,
    };
    let costs = [
        cost("2026-11-09T00:10:00Z", 1_000_000),
        cost("2026-11-15T23:59:59Z", 2_500_000),
        // 月曜 0 時に終わる行は、次の週（castlist の窓と同じく、終わりの時刻で決める）。
        cost("2026-11-16T00:00:00Z", 500_000),
        cost("2026-12-03T20:00:00Z", 7),
    ];
    let got = weeks(w, at(NOW), &[], None, None, Some(&costs));
    assert_eq!(
        got.iter().map(|s| s.cost).collect::<Vec<_>>(),
        [Some(3_500_000), Some(500_000), Some(0), Some(7)]
    );
}

#[test]
fn repo_ごとの表は_窓の全体で_デプロイの多い順_復元は閉じた障害が無ければ無い() {
    let mut few = repo("o/few", [(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)]);
    few.total.lead_time = Some(5.9);
    few.total.recoveries = 2;
    few.total.recovery = Some(1.5);
    few.levels.deployment_frequency = Some("elite".to_owned());
    let mut many = repo("o/many", [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)]);
    // 閉じた障害が無いのに中央が在る答えでも、出さない。
    many.total.recovery = Some(9.0);
    let shown = [few.clone(), many.clone()];
    let mut recorded_few = few.clone();
    recorded_few.total.deployments = 5;
    let got = repos(&shown, Some(&[recorded_few, many.clone()]));
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].name, "o/many");
    assert_eq!(got[0].deployments, 65);
    assert_eq!(got[0].inferred, Some(0));
    assert_eq!(got[0].recovery, None);
    assert_eq!(got[0].failure_rate, Some(0.0));
    assert_eq!(got[1].name, "o/few");
    assert_eq!(got[1].deployments, 9);
    assert_eq!(got[1].inferred, Some(4));
    assert_eq!(got[1].failure_rate, Some(4.0 / 9.0));
    assert_eq!(got[1].inferred_failed, 2);
    assert_eq!(got[1].lead_time, Some(5.9));
    assert_eq!(got[1].recovery, Some(1.5));
    assert_eq!(got[1].levels.deployment_frequency.as_deref(), Some("elite"));
    // 記した物だけを出す時は、推し量りが無い。
    assert!(repos(&shown, None).iter().all(|r| r.inferred.is_none()));
    // デプロイが同じなら名の順。
    let a = repo("o/b", [(1, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]);
    let b = repo("o/a", [(0, 0, 0), (1, 0, 0), (0, 0, 0), (0, 0, 0)]);
    let names: Vec<String> = repos(&[a, b], None).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["o/a", "o/b"]);
}

#[test]
fn 取り込みの時刻は_changes_の回のいちばん古い終わりで_回の無い_repo_を挙げる() {
    let states = vec![
        (
            "o/old".to_owned(),
            vec![
                ("changes".to_owned(), at("2026-12-03T20:35:02Z")),
                // changes でない回は見ない。
                ("commits".to_owned(), at("2026-12-01T00:00:00Z")),
            ],
        ),
        (
            "o/many".to_owned(),
            vec![("changes".to_owned(), at("2026-12-03T20:35:28Z"))],
        ),
        (
            "o/new".to_owned(),
            vec![("releases".to_owned(), at("2026-12-03T00:00:00Z"))],
        ),
    ];
    assert_eq!(
        synced(&states),
        Synced {
            oldest: Some((at("2026-12-03T20:35:02Z"), "o/old".to_owned())),
            never: vec!["o/new".to_owned()],
        }
    );
    assert_eq!(synced(&[]), Synced::default());
}
