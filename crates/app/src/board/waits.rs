//! メンバーの待ちと、止まっている時間の、字と色。
use egui::Color32;
use lightboard_core::board::{Member, Pace, Permit, Wait, WaitKind, permit_wait};

use crate::i18n::{lasted, t, t_with};
use crate::network::stage::Role;

/// 長く止まっている印の色（図の地は、いつも暗い）。
const STUCK: Color32 = Color32::from_rgb(255, 128, 112);
/// 図の名の下に出す待ちの、字の数の上限。
const MOST: usize = 24;

/// 待ちの字。種類だけの待ちは、種類の名。許し待ちは、頭を外した残り（頭は `permit` の印で出す）。
pub fn words(wait: &Wait) -> String {
    let text = wait.text.as_deref().map(str::trim);
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        return permit_wait(text).map_or(text, |(_, rest)| rest).to_owned();
    }
    match wait.kind {
        WaitKind::Work => t("board-wait-work"),
        WaitKind::Pm => t("board-wait-pm"),
        WaitKind::Tpm => t("board-wait-tpm"),
        WaitKind::Review => t("board-wait-review"),
        WaitKind::Lead => t("board-wait-lead"),
        WaitKind::Other => t("board-wait-other"),
    }
}

/// HUMAN の待ちの頭（roster の `WAIT.human` と、前の名 CEO・PM）。TPM・Director の札では外し、確認の数か手の印に替える（t-baw9）。
const CEO_HEADS: [&str; 3] = ["回答待ち(HUMAN): ", "回答待ち(CEO): ", "回答待ち(PM): "];

/// CEO の待ちの、頭を外した「何を」。CEO の待ちでない・字が無いなら無い。
pub fn ceo_what(wait: &Wait) -> Option<&str> {
    if wait.kind != WaitKind::Pm {
        return None;
    }
    let text = wait.text.as_deref()?.trim();
    let what = CEO_HEADS
        .iter()
        .find_map(|head| text.strip_prefix(head))
        .unwrap_or(text)
        .trim();
    (!what.is_empty()).then_some(what)
}

/// TPM・Director の札の、CEO の待ちの字と、CEO の番か（t-baw9）。`owed` は、その札の組織の返事待ちの確認の数
/// （`turns::pm_owed_by`）。手を頼んだ回と確認の在る回は番。確認が 0 件なら番と言わない（画面で書いた問いは、lightboard に
/// 見えない。字は知っている事だけを言う）。CEO の待ちでなければ無い。
pub fn ceo(wait: &Wait, owed: usize) -> Option<(String, bool)> {
    if wait.kind != WaitKind::Pm {
        return None;
    }
    // 頭は短く（札は頭も含めて MOST で切るので、英でも「何を」が読める長さに）。
    let head = if wait.hand {
        t("board-ceo-hand")
    } else {
        t_with("board-ceo-owed", [("count", owed.into())])
    };
    let line = match ceo_what(wait) {
        Some(what) => t_with(
            "board-ceo-line",
            [("head", head.into()), ("what", what.into())],
        ),
        None => head,
    };
    Some((line, wait.hand || owed > 0))
}

/// 割り当て待ち（CPU負荷が高い試し。t-9eh8）なら、その印の字。
pub fn permit(wait: &Wait) -> Option<String> {
    let (permit, _) = permit_wait(wait.text.as_deref()?)?;
    Some(match permit {
        Permit::Asked => t("board-permit-asked"),
        Permit::Queue => t("board-permit-queue"),
        Permit::Load => t("board-permit-load"),
    })
}

/// 止まっている時間の字。
pub fn still(member: &Member, now: i64) -> String {
    if member.pace == Pace::Busy {
        return t("board-busy");
    }
    match member.still {
        Some(still) => {
            let time = lasted(now - still.since).into();
            if still.told {
                t_with("board-still-told", [("lasted", time)])
            } else {
                t_with("board-still", [("lasted", time)])
            }
        }
        None => t("board-still-unknown"),
    }
}

/// 図の名の下に出す 1 行（待ちと、止まっている時間）と、その色。待ちを言っていなければ無い。
/// 許し待ちは、頭を印に替えてから、印と残りを合わせて切る（頭の 23 字で字の数を埋めず、1 行は前と同じ長さまで。
/// 長い名札は図で置き場を失う。t-9eh8 の review-7）。色は CEO の手が要らない待ちの色。
/// `owed` は、TPM・Director の札だけが渡す、その組織の返事待ちの確認の数。渡すと CEO の待ちを [`ceo`] の字にし、
/// CEO の番でなければ `mute` の色にする（t-baw9）。メンバーの札は渡さず、今までどおり。
pub fn brief(
    member: &Member,
    now: i64,
    ink: Color32,
    owed: Option<(usize, Color32)>,
) -> Option<(String, Color32)> {
    let wait = member.wait.as_ref()?;
    let permit = permit(wait);
    let ceo = owed.and_then(|(count, mute)| Some((ceo(wait, count)?, mute)));
    let mut line = match (&ceo, &permit) {
        (Some(((line, _), _)), _) => line.clone(),
        (None, Some(permit)) => format!("{permit}: {}", words(wait)),
        (None, None) => words(wait),
    };
    if let Some((end, _)) = line.char_indices().nth(MOST) {
        line.truncate(end);
        line.push('…');
    }
    if let Some(still) = member.still.filter(|_| member.pace != Pace::Busy) {
        line = format!("{line}・{}", lasted(now - still.since));
    }
    let ink = if member.pace == Pace::Stuck {
        STUCK
    } else if let Some(((_, false), mute)) = ceo {
        mute
    } else if wait.hand {
        Role::Human.color()
    } else if permit.is_some() {
        ink
    } else {
        match wait.kind {
            WaitKind::Work | WaitKind::Other => ink,
            WaitKind::Pm => Role::Human.color(),
            WaitKind::Tpm => Role::Tpm.color(),
            WaitKind::Review => Role::StaffEngineer.color(),
            WaitKind::Lead => Role::TechLead.color(),
        }
    };
    Some((line, ink))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Color32 = Color32::from_rgb(1, 2, 3);

    fn member(kind: WaitKind, text: &str) -> Member {
        Member {
            id: "t-9eh8".to_owned(),
            name: "t-9eh8.1".to_owned(),
            role: Some("software-engineer".to_owned()),
            project: None,
            org: None,
            task: Some("t-9eh8".to_owned()),
            address: None,
            lead: None,
            tier: None,
            model: None,
            effort: None,
            since: 0,
            active: None,
            wait: Some(Wait {
                kind,
                text: Some(text.to_owned()),
                hand: false,
                changed: 0,
                skewed: false,
            }),
            still: None,
            pace: Pace::Quiet,
        }
    }

    #[test]
    fn 許し待ちは_頭を印に替えて合わせて切り_ceo_の手が要らない色にする() {
        // 返事待ち（種類は TPM の答え待ち）。頭だけで 23 字あるので、印に替えずに切ると何の許しかが読めない（t-9eh8 の review-3）。
        // 印と残りを合わせて MOST で切り、1 行は前の上限（MOST＋「…」）を越えない（名札が図の置き場を失わない。review-7）。
        let asked = member(
            WaitKind::Tpm,
            "回答待ち(TPM): 割り当て待ち（返事待ち）: wasm の release build。CEO の手: 要りません（判じるのは DevOps）",
        );
        let (line, ink) = brief(&asked, 0, INK, None).unwrap();
        assert_eq!(line, "割り当て待ち・返事待ち: wasm の rele…");
        assert_eq!(ink, INK);
        assert_eq!(line.chars().count(), MOST + 1);
        // 答えの後の待ち（頭の無い字。種類は other）。
        let queue = member(
            WaitKind::Other,
            "割り当て待ち（順番待ち）: e2e。2026-12-25T23:06:37Z の後に頼み直す。CEO の手: 要りません（判じるのは DevOps）",
        );
        assert_eq!(
            brief(&queue, 0, INK, None).unwrap().0,
            "割り当て待ち・順番待ち: e2e。2026-12…"
        );
        assert_eq!(
            words(queue.wait.as_ref().unwrap()),
            "e2e。2026-12-25T23:06:37Z の後に頼み直す。CEO の手: 要りません（判じるのは DevOps）"
        );
        let load = member(WaitKind::Other, "割り当て待ち（環境が混んでいる）: build");
        assert_eq!(
            permit(load.wait.as_ref().unwrap()).as_deref(),
            Some("割り当て待ち・環境が混んでいる")
        );
    }

    #[test]
    fn 許し待ちでない字は今のまま() {
        let tpm = member(WaitKind::Tpm, "回答待ち(TPM): 次の依頼");
        assert_eq!(permit(tpm.wait.as_ref().unwrap()), None);
        assert_eq!(
            brief(&tpm, 0, INK, None).unwrap(),
            ("回答待ち(TPM): 次の依頼".to_owned(), Role::Tpm.color())
        );
        // 前の字（重い試し）には印を付けない。
        let old = member(WaitKind::Tpm, "回答待ち(TPM): 重い試しの許し");
        assert_eq!(permit(old.wait.as_ref().unwrap()), None);
    }

    const MUTE: Color32 = Color32::from_rgb(4, 5, 6);

    fn ceo_member(text: &str, hand: bool) -> Member {
        let mut director = member(WaitKind::Pm, text);
        director.role = Some("director".to_owned());
        if let Some(wait) = director.wait.as_mut() {
            wait.hand = hand;
        }
        director
    }

    #[test]
    fn tpm_と_director_の札の_ceo_の待ちは_確認の数で字と色を決める() {
        // ① 返事待ちの確認が在る: 数を頭に、CEO の色。
        let director = ceo_member("回答待ち(CEO): t-zekm の確認", false);
        assert_eq!(
            brief(&director, 0, INK, Some((2, MUTE))).unwrap(),
            ("確認 2 件・t-zekm の確認".to_owned(), Role::Human.color())
        );
        // ② 確認が 0 件: 番と言わず、灰。
        let next = ceo_member("回答待ち(CEO): 次の指示", false);
        assert_eq!(
            brief(&next, 0, INK, Some((0, MUTE))).unwrap(),
            ("確認 0 件・次の指示".to_owned(), MUTE)
        );
        // ③ 手を頼んだ: 数に依らず、手の字と CEO の色。
        let hand = ceo_member("回答待ち(CEO): Jira の画面で権限を足す", true);
        assert_eq!(
            brief(&hand, 0, INK, Some((0, MUTE))).unwrap(),
            (
                "HUMAN の手待ち・Jira の画面で権限を足…".to_owned(),
                Role::Human.color()
            )
        );
    }

    #[test]
    fn ceo_の待ちは_前の名の頭も外し_字の無い待ちは頭だけにする() {
        for head in ["回答待ち(HUMAN): ", "回答待ち(CEO): ", "回答待ち(PM): "] {
            let wait = ceo_member(&format!("{head}指示"), false);
            assert_eq!(
                brief(&wait, 0, INK, Some((1, MUTE))).unwrap().0,
                "確認 1 件・指示",
                "{head}"
            );
        }
        let mut bare = ceo_member("", false);
        if let Some(wait) = bare.wait.as_mut() {
            wait.text = None;
        }
        assert_eq!(
            brief(&bare, 0, INK, Some((0, MUTE))).unwrap(),
            ("確認 0 件".to_owned(), MUTE)
        );
        // 長い字は今までどおり MOST で切る。
        let long = ceo_member(
            "回答待ち(CEO): 次の指示（各計画・結果は届き次第お見せする）",
            false,
        );
        let line = brief(&long, 0, INK, Some((0, MUTE))).unwrap().0;
        assert_eq!(line.chars().count(), MOST + 1);
        assert!(line.starts_with("確認 0 件・次の指示"));
    }

    #[test]
    fn 数を渡さない札と_ceo_でない待ちは今のまま() {
        // メンバーの札（数を渡さない）は、状態の字をそのまま CEO の色で。
        let own = ceo_member("回答待ち(CEO): 案の選び", false);
        assert_eq!(
            brief(&own, 0, INK, None).unwrap(),
            ("回答待ち(CEO): 案の選び".to_owned(), Role::Human.color())
        );
        // TPM の札でも、CEO の待ちでなければ今のまま（許し待ちも）。
        let tpm = member(WaitKind::Tpm, "回答待ち(TPM): 次の依頼");
        assert_eq!(
            brief(&tpm, 0, INK, Some((3, MUTE))).unwrap(),
            ("回答待ち(TPM): 次の依頼".to_owned(), Role::Tpm.color())
        );
        let asked = member(
            WaitKind::Tpm,
            "回答待ち(TPM): 割り当て待ち（返事待ち）: build",
        );
        assert_eq!(
            brief(&asked, 0, INK, Some((3, MUTE))).unwrap().0,
            "割り当て待ち・返事待ち: build"
        );
    }

    #[test]
    fn 英の札でも_頭を短くして_何をが読める() {
        crate::i18n::set(crate::i18n::Lang::En);
        let next = ceo_member("回答待ち(CEO): watering_schedule", false);
        let none = brief(&next, 0, INK, Some((0, MUTE))).unwrap().0;
        let hand = ceo_member("回答待ち(CEO): unlock_the_vault", true);
        let hand = brief(&hand, 0, INK, Some((0, MUTE))).unwrap().0;
        crate::i18n::set(crate::i18n::Lang::Ja);
        assert_eq!(none, "0 to confirm · watering_…");
        // HUMAN は CEO より 2 字長いので、何をが 2 字早く切れる（local-78）。
        assert_eq!(hand, "HUMAN to act · unlock_th…");
    }

    #[test]
    fn 止まっている時間は_手を動かしているか_道具の呼びか待ちの替えからの長さか_分からないと書く() {
        // 図の点に指を重ねた欄が出す字（前は一覧の板の行も出していた。板を外した後は、ここで見る。AI-134）。
        use lightboard_core::board::Still;
        crate::i18n::set(crate::i18n::Lang::Ja);
        const MINUTE: i64 = 60_000;
        let now = 100 * MINUTE;
        let mut someone = member(WaitKind::Work, "作業中: 柵を塗る");
        someone.pace = Pace::Busy;
        assert_eq!(still(&someone, now), "手を動かしている");
        someone.pace = Pace::Quiet;
        someone.still = Some(Still {
            since: now - 20 * MINUTE,
            told: false,
        });
        assert_eq!(still(&someone, now), "止まって 20 分");
        // 道具の呼びの記録が無ければ、この状態になってからの長さだと分かるように。
        someone.still = Some(Still {
            since: now - 5 * MINUTE,
            told: true,
        });
        assert_eq!(still(&someone, now), "この状態になって 5 分");
        someone.still = None;
        assert_eq!(still(&someone, now), "止まっている時間は分からない");
    }
}
