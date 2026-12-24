//! メンバーの待ちと、止まっている時間の、字と色。
use egui::{Color32, Ui};
use lightboard_core::board::{Member, Pace, Wait, WaitKind};

use crate::i18n::{lasted, t, t_with};
use crate::network::stage::Role;
use crate::theme::colors;

/// 長く止まっている印の色（図の地は、いつも暗い）。
const STUCK: Color32 = Color32::from_rgb(255, 128, 112);
/// 図の名の下に出す待ちの、字の数の上限。
const MOST: usize = 24;

/// 待ちの字。種類だけの待ちは、種類の名。
pub fn words(wait: &Wait) -> String {
    let text = wait.text.as_deref().map(str::trim);
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        return text.to_owned();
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
pub fn brief(member: &Member, now: i64, ink: Color32) -> Option<(String, Color32)> {
    let wait = member.wait.as_ref()?;
    let mut line = words(wait);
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
