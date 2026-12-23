//! 時刻の字。中では UNIX のミリ秒で持ち、画面には日本の時刻（UTC+9）で出す。
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// 画面に出す時刻のずれ（日本の時刻）。
pub const OFFSET: UtcOffset = match UtcOffset::from_hms(9, 0, 0) {
    Ok(offset) => offset,
    Err(_) => UtcOffset::UTC,
};

/// ミリ秒を時刻にする。扱える範囲（西暦 9999 年まで）の外なら、1970 年の初め。
pub fn at(millis: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// 時刻をミリ秒にする（ミリ秒より下は切り捨て）。
pub fn millis(at: OffsetDateTime) -> i64 {
    at.unix_timestamp() * 1000 + i64::from(at.millisecond())
}

/// RFC 3339 の字をミリ秒にする。
pub fn parse(text: &str) -> Option<i64> {
    OffsetDateTime::parse(text, &Rfc3339).ok().map(millis)
}

/// 日本の時刻。扱える範囲の外なら、1970 年の初め。
pub fn japan(millis: i64) -> OffsetDateTime {
    at(millis)
        .checked_to_offset(OFFSET)
        .unwrap_or_else(|| OffsetDateTime::UNIX_EPOCH.to_offset(OFFSET))
}

/// 日本の時刻の字（`2026-11-23 09:00:00`）。
pub fn local(millis: i64) -> String {
    let t = japan(millis);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

/// 短い字（日本の時刻の `11-23 09:00`。一覧の行に出す）。
pub fn short(millis: i64) -> String {
    let full = local(millis);
    full.get(5..16).unwrap_or(&full).to_owned()
}

/// RFC 3339 の字（日本の時刻。`2026-11-23T09:00:00+09:00`）。URL に書く。
pub fn rfc3339(millis: i64) -> String {
    japan(millis).format(&Rfc3339).unwrap_or_default()
}

/// ISO 8601 の字（UTC・ミリ秒まで。`2026-11-23T00:00:00.000Z`）。時刻に重ねた時に出す。
pub fn iso(millis: i64) -> String {
    let t = at(millis);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.millisecond()
    )
}
