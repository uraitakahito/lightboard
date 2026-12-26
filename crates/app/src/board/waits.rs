//! メンバーの待ちと、止まっている時間の、字と色。
use egui::{Color32, Ui};
use lightboard_core::board::{Member, Pace, Permit, Wait, WaitKind, permit_wait};

use crate::i18n::{lasted, t, t_with};
use crate::network::stage::Role;
use crate::theme::colors;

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

/// 許し待ち（CPU負荷が高い試し。t-9eh8）なら、その印の字。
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
pub fn brief(member: &Member, now: i64, ink: Color32) -> Option<(String, Color32)> {
    let wait = member.wait.as_ref()?;
    let permit = permit(wait);
    let mut line = match &permit {
        Some(permit) => format!("{permit}: {}", words(wait)),
        None => words(wait),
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

/// 一覧の、止まっている時間の色。
pub fn ink(ui: &Ui, member: &Member) -> Color32 {
    let colors = colors(ui);
    match member.pace {
        Pace::Stuck => colors.bad,
        Pace::Busy => colors.good,
        Pace::Quiet => colors.mute,
    }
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
            "回答待ち(TPM): 許し待ち（返事待ち）: wasm の release build。CEO の手: 要りません（判じるのは DevOps）",
        );
        let (line, ink) = brief(&asked, 0, INK).unwrap();
        assert_eq!(line, "許し待ち・返事待ち: wasm の releas…");
        assert_eq!(ink, INK);
        assert_eq!(line.chars().count(), MOST + 1);
        // 答えの後の待ち（頭の無い字。種類は other）。
        let queue = member(
            WaitKind::Other,
            "許し待ち（順番待ち）: e2e。2026-12-25T23:06:37Z の後に頼み直す。CEO の手: 要りません（判じるのは DevOps）",
        );
        assert_eq!(
            brief(&queue, 0, INK).unwrap().0,
            "許し待ち・順番待ち: e2e。2026-12-2…"
        );
        assert_eq!(
            words(queue.wait.as_ref().unwrap()),
            "e2e。2026-12-25T23:06:37Z の後に頼み直す。CEO の手: 要りません（判じるのは DevOps）"
        );
        let load = member(WaitKind::Other, "許し待ち（環境が混んでいる）: build");
        assert_eq!(
            permit(load.wait.as_ref().unwrap()).as_deref(),
            Some("許し待ち・環境が混んでいる")
        );
    }

    #[test]
    fn 許し待ちでない字は今のまま() {
        let tpm = member(WaitKind::Tpm, "回答待ち(TPM): 次の依頼");
        assert_eq!(permit(tpm.wait.as_ref().unwrap()), None);
        assert_eq!(
            brief(&tpm, 0, INK).unwrap(),
            ("回答待ち(TPM): 次の依頼".to_owned(), Role::Tpm.color())
        );
        // 前の字（重い試し）には印を付けない。
        let old = member(WaitKind::Tpm, "回答待ち(TPM): 重い試しの許し");
        assert_eq!(permit(old.wait.as_ref().unwrap()), None);
    }
}
