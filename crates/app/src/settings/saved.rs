//! この browser に覚えている lightboard の値の、まとまり（設定の「覚えている物」の 1 行ずつ）。
//!
//! 戻すのも消すのも、覚える所から消す（既定 = 覚えていない）。消した知らせはほかの tab にも届き、受けた tab は、tab ごとに
//! 持つ見せ方でも、その値を手元で既定にする（[`crate::App::forget`]）。消さない物は [`KEPT`] に書く。
use crate::board::cards::FOLDED;
use crate::i18n::t;
use crate::{messages, sound, tasks, unread};

use super::{LANG, LANG_COOKIE, SETTINGS, SKIN};

/// まとまり 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// 課題の一覧で外した project。
    Hidden,
    /// ページの未読（始まりの時刻と、開いたページ）。
    Unread,
    /// メッセージの行の密度。
    Density,
    /// 現況のたたんだ板。
    Folded,
    /// 設定（音・言語・見た目）。
    Settings,
}

impl Group {
    /// 並べる順。
    pub const ALL: [Self; 5] = [
        Self::Hidden,
        Self::Unread,
        Self::Density,
        Self::Folded,
        Self::Settings,
    ];

    /// 覚える所の名（消すのは、これだけ）。
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Hidden => &[tasks::HIDDEN],
            Self::Unread => &[unread::SINCE, unread::SEEN],
            Self::Density => &[messages::DENSITY],
            Self::Folded => &[FOLDED],
            // 言語の写しは、ほかの tab に知らせるためだけの物（言語そのものは cookie。[`KEPT`]）。
            Self::Settings => &[sound::SOUND, SETTINGS, LANG, SKIN],
        }
    }

    /// 名。
    pub fn title(self) -> String {
        match self {
            Self::Hidden => t("saved-hidden"),
            Self::Unread => t("saved-unread"),
            Self::Density => t("saved-density"),
            Self::Folded => t("saved-folded"),
            Self::Settings => t("saved-settings"),
        }
    }

    /// 消した後に起きる事（押す前に読む字）。
    pub fn after(self) -> String {
        match self {
            Self::Hidden => t("saved-hidden-after"),
            Self::Unread => t("saved-unread-after"),
            Self::Density => t("saved-density-after"),
            Self::Folded => t("saved-folded-after"),
            Self::Settings => t("saved-settings-after"),
        }
    }

    /// 覚える所の名の、まとまり。
    pub fn of(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|group| group.names().contains(&name))
    }
}

/// 消さない物（「みな消す」の確かめに、その訳と並べる）: 言語の cookie（server も読む）と、鳴らした待ちの記録（消すと、
/// 同じ待ちでもう 1 度鳴りうる）。
pub const KEPT: [&str; 2] = [LANG_COOKIE, sound::RUNG];

/// 画面に並べる 1 行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub group: Group,
    /// 今の中身（読める字）。
    pub content: String,
    /// 既定と違う（戻す物が在る）。
    pub kept: bool,
}
