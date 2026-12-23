//! 期間（使用量・相関図の絞り込みの「から」と「まで」）。時刻は UNIX のミリ秒。
//!
//! 欄に打つ字と、日の境は、日本の時刻。URL には、RFC 3339 の時刻か、欄の字のまま（日本の時刻と読む）で書ける。
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use crate::clock;

/// 期間が無い時の長さと、期間の上限（日数）。
pub const DEFAULT_DAYS: i64 = 7;
pub const MAX_DAYS: i64 = 31;

/// 受ける年（書かれた時刻の年）。端の年は、日本の時刻にすると扱える範囲を出るので、入口で断る。
const YEARS: std::ops::RangeInclusive<i32> = 2000..=2100;

const SECOND: i64 = 1000;
const HOUR: i64 = 3600 * SECOND;
const DAY: i64 = 24 * HOUR;

/// 期間（`from <= 時刻 < to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub from: i64,
    pub to: i64,
}

/// 期間にできない訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// 終わりが始めより後でない。
    NotAfter,
    /// 揃えた後で [`MAX_DAYS`] 日を越える。
    TooLong,
    /// 終わりを打たずに、始めだけを先の時刻にした。
    StartsLater,
}

/// 時の境に揃えた期間。始めは時の初めに切り下げ、終わりは時の境に切り上げる: 使用量の行が期間に入るかは、行の終わりの
/// 時刻で決まるので、時の途中で切ると、端の 1 時間の行が欠けたり余ったりする（日本の時刻と UTC は、時の境が同じ）。
/// 終わりが無ければ今まで、始めが無ければ、揃えた終わりの [`DEFAULT_DAYS`] 日前から。
pub fn align(from: Option<i64>, to: Option<i64>, now: i64) -> Result<Window, Misfit> {
    if to.is_none() && from.is_some_and(|from| from >= now) {
        return Err(Misfit::StartsLater);
    }
    let end = to.unwrap_or(now);
    let to = ceil_hour(end);
    let start = from.unwrap_or(to - DEFAULT_DAYS * DAY);
    if end <= start {
        return Err(Misfit::NotAfter);
    }
    let from = start - start.rem_euclid(HOUR);
    if to - from > MAX_DAYS * DAY {
        return Err(Misfit::TooLong);
    }
    Ok(Window { from, to })
}

fn ceil_hour(at: i64) -> i64 {
    at + (-at).rem_euclid(HOUR)
}

/// 引数か欄の字を、時刻に読む。RFC 3339 の時刻か、日本の時刻の `YYYY-MM-DDTHH:MM`（日付と時刻の間は空きでもよい。
/// 秒・ミリ秒まで書ける）。読めないか、[`YEARS`] の外なら `None`。
pub fn parse(text: &str) -> Option<i64> {
    let text = text.trim().replacen(' ', "T", 1);
    let rfc3339 = |text: &str| OffsetDateTime::parse(text, &Rfc3339).ok();
    let at = rfc3339(&text).or_else(|| {
        let seconds = if text.len() == 16 { ":00" } else { "" };
        rfc3339(&format!("{text}{seconds}+09:00"))
    })?;
    YEARS.contains(&at.year()).then(|| clock::millis(at))
}

/// 欄に出す字（日本の時刻の `YYYY-MM-DD HH:MM`。秒・ミリ秒は、0 でない時だけ）。[`parse`] で同じ時刻に戻る。
pub fn field(at: i64) -> String {
    let full = clock::local(at);
    match (at.rem_euclid(60 * SECOND), at.rem_euclid(SECOND)) {
        (0, _) => full.get(..16).unwrap_or(&full).to_owned(),
        (_, 0) => full,
        (_, millis) => format!("{full}.{millis:03}"),
    }
}

/// すぐ選べる期間。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    /// 直近 1 時間（今まで）。
    Hour,
    /// 今日（日本の時刻の 0 時から、次の 0 時まで）。
    Today,
    Yesterday,
    /// 直近 7 日（今まで）。
    Week,
}

impl Quick {
    pub const ALL: [Self; 4] = [Self::Hour, Self::Today, Self::Yesterday, Self::Week];

    /// 今 `now` の時の期間。今までの物は、今の秒を切り上げる（今の秒の中に来た記録も入れる）。
    pub fn window(self, now: i64) -> Window {
        let until = now + (-now).rem_euclid(SECOND);
        let today = clock::japan(now).replace_time(time::Time::MIDNIGHT);
        let days = |from: i64, to: i64| Window {
            from: clock::millis(today + Duration::days(from)),
            to: clock::millis(today + Duration::days(to)),
        };
        match self {
            Self::Hour => Window {
                from: until - HOUR,
                to: until,
            },
            Self::Today => days(0, 1),
            Self::Yesterday => days(-1, 0),
            Self::Week => Window {
                from: until - 7 * DAY,
                to: until,
            },
        }
    }
}
