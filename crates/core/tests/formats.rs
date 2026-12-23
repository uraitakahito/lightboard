//! 数・時刻・期間・URL の引数の、字の決まり。
use lightboard_core::period::{Misfit, Quick, Window, align};
use lightboard_core::{clock, number, period, query};

/// RFC 3339 の字の時刻。
fn at(text: &str) -> i64 {
    period::parse(text).unwrap_or_else(|| panic!("{text} を読めない"))
}

fn window(from: &str, to: &str) -> Window {
    Window {
        from: at(from),
        to: at(to),
    }
}

#[test]
fn 額はドルの小数_2_桁_比は小数_1_桁_トークンは千の単位() {
    for (micro, text) in [
        (0, "$0.00"),
        (4_999, "$0.00"),
        (5_000, "$0.01"),
        (7_260_000, "$7.26"),
        (1_234_567_890_000, "$1,234,567.89"),
    ] {
        assert_eq!(number::dollars(micro), text);
    }
    for (n, text) in [
        (0, "0"),
        (999, "999"),
        (1_000, "1,000"),
        (-50_000, "-50,000"),
    ] {
        assert_eq!(number::count(n), text);
    }
    for (part, whole, text) in [
        (1, 8, Some("12.5%")),
        (250_000, 7_260_000, Some("3.4%")),
        (1, 2_000, Some("0.1%")),
        (0, 5, Some("0.0%")),
        (5, 5, Some("100.0%")),
        (0, 0, None),
    ] {
        assert_eq!(number::percent(part, whole).as_deref(), text);
    }
    for (tokens, text) in [
        (0, "0k"),
        (121_499, "121k"),
        (121_500, "122k"),
        (1_000_000, "1,000k"),
    ] {
        assert_eq!(number::kilo(tokens), text);
    }
}

#[test]
fn 一リクエストあたりの額は小数_3_桁_リクエストが無ければ無い() {
    assert_eq!(
        number::per_request(7_260_000, 78).as_deref(),
        Some("$0.093")
    );
    assert_eq!(number::per_request(1_500, 3).as_deref(), Some("$0.001"));
    assert_eq!(number::per_request(0, 3).as_deref(), Some("$0.000"));
    assert_eq!(number::per_request(5, 0), None);
}

#[test]
fn 時刻は日本の時刻で出し_重ねる字と_url_の字は別の形() {
    let t = at("2026-11-23T00:00:00.123Z");
    assert_eq!(clock::local(t), "2026-11-23 09:00:00");
    assert_eq!(clock::short(t), "11-23 09:00");
    assert_eq!(clock::iso(t), "2026-11-23T00:00:00.123Z");
    assert_eq!(
        clock::rfc3339(at("2026-11-22T15:30:05Z")),
        "2026-11-23T00:30:05+09:00"
    );
    // 日本の時刻にすると扱える範囲を出る時刻でも、止まらない。
    for millis in [253_402_300_799_000, i64::MAX, i64::MIN] {
        assert_eq!(clock::local(millis), "1970-01-01 09:00:00");
        assert_eq!(clock::rfc3339(millis), "1970-01-01T09:00:00+09:00");
    }
}

#[test]
fn 期間の字は_rfc_3339_か_日本の時刻で読む() {
    let t = at("2026-11-22T01:30:00Z");
    for text in [
        "2026-11-22T10:30:00+09:00",
        "2026-11-22T10:30",
        "2026-11-22 10:30",
        " 2026-11-22 10:30:00 ",
        "2026-11-22T10:30:00.000",
    ] {
        assert_eq!(period::parse(text), Some(t), "{text}");
    }
    for text in [
        "",
        "きのう",
        "2026-11-22",
        "2026-13-01T00:00",
        "10:30",
        // 2000 年から 2100 年の外は、読めない字と同じ（端の年は、日本の時刻にすると扱える範囲を出る）。
        "9999-12-31T23:59:59Z",
        "0001-01-01T00:00",
        "1999-12-31T23:59:59Z",
        "2101-01-01T00:00",
    ] {
        assert_eq!(period::parse(text), None, "{text}");
    }
}

#[test]
fn 欄の字は_読み戻すと同じ時刻() {
    for (iso, text) in [
        ("2026-11-22T01:30:00Z", "2026-11-22 10:30"),
        ("2026-11-22T01:30:05Z", "2026-11-22 10:30:05"),
        ("2026-11-22T01:30:05.040Z", "2026-11-22 10:30:05.040"),
        ("2026-11-22T01:30:00.040Z", "2026-11-22 10:30:00.040"),
    ] {
        assert_eq!(period::field(at(iso)), text);
        assert_eq!(period::parse(text), Some(at(iso)));
    }
}

#[test]
fn 期間は_始めを時の初めに切り下げ_終わりを時の境に切り上げる() {
    let now = at("2026-11-28T03:20:15Z");
    let align = |from: Option<&str>, to: Option<&str>| align(from.map(at), to.map(at), now);
    assert_eq!(
        align(
            Some("2026-11-22T10:30:00+09:00"),
            Some("2026-11-22T12:10:00.250+09:00")
        ),
        Ok(window("2026-11-22T01:00:00Z", "2026-11-22T04:00:00Z"))
    );
    // ちょうどの時は、そのまま。
    assert_eq!(
        align(Some("2026-11-22T01:00:00Z"), Some("2026-11-22T03:00:00Z")),
        Ok(window("2026-11-22T01:00:00Z", "2026-11-22T03:00:00Z"))
    );
    // 期間が無ければ、今を切り上げた時刻までの 7 日。始めだけなら、今まで。
    assert_eq!(
        align(None, None),
        Ok(window("2026-11-21T04:00:00Z", "2026-11-28T04:00:00Z"))
    );
    assert_eq!(
        align(Some("2026-11-27T00:10:00Z"), None),
        Ok(window("2026-11-27T00:00:00Z", "2026-11-28T04:00:00Z"))
    );
}

#[test]
fn 期間は_揃えた後で_31_日まで_終わりは始めより後() {
    let now = at("2026-11-28T03:20:15Z");
    let align = |from: &str, to: &str| align(Some(at(from)), Some(at(to)), now).err();
    assert_eq!(align("2026-10-01T00:00:00Z", "2026-11-01T00:00:00Z"), None);
    for (from, to, why) in [
        (
            "2026-10-01T00:00:00Z",
            "2026-11-01T00:00:01Z",
            Misfit::TooLong,
        ),
        (
            "2026-09-30T23:59:59Z",
            "2026-11-01T00:00:00Z",
            Misfit::TooLong,
        ),
        (
            "2026-11-22T03:00:00Z",
            "2026-11-22T03:00:00Z",
            Misfit::NotAfter,
        ),
        // 揃えると 1 時間の期間に見えてしまう物も、終わりが前なら断る。
        (
            "2026-11-22T03:30:00Z",
            "2026-11-22T03:10:00Z",
            Misfit::NotAfter,
        ),
    ] {
        assert_eq!(align(from, to), Some(why), "{from}〜{to}");
    }
    assert_eq!(
        period::align(Some(now + 1), None, now),
        Err(Misfit::StartsLater)
    );
}

#[test]
fn すぐ選ぶ期間は_今までか_日本の時刻の日() {
    // 日本の時刻では 11-28 の 0 時 20 分（UTC では前の日）。
    let now = at("2026-11-27T15:20:15.250Z");
    let of = |quick: Quick| quick.window(now);
    assert_eq!(
        of(Quick::Hour),
        window("2026-11-27T14:20:16Z", "2026-11-27T15:20:16Z")
    );
    assert_eq!(
        of(Quick::Today),
        window("2026-11-28T00:00:00+09:00", "2026-11-29T00:00:00+09:00")
    );
    assert_eq!(
        of(Quick::Yesterday),
        window("2026-11-27T00:00:00+09:00", "2026-11-28T00:00:00+09:00")
    );
    assert_eq!(
        of(Quick::Week),
        window("2026-11-20T15:20:16Z", "2026-11-27T15:20:16Z")
    );
}

#[test]
fn 引数は_読んで書くと同じ並びに戻り_空の値は落ちる() {
    let pairs =
        query::parse("?label=tpm.key:t-1&label=a%3A%E3%81%82+b&from=&to=2026-11-22T10%3A30");
    assert_eq!(
        pairs,
        [
            ("label".to_owned(), "tpm.key:t-1".to_owned()),
            ("label".to_owned(), "a:あ b".to_owned()),
            ("to".to_owned(), "2026-11-22T10:30".to_owned()),
        ]
    );
    let url = query::url("/usage/", &pairs);
    assert_eq!(
        url,
        "/usage/?label=tpm.key:t-1&label=a:%E3%81%82%20b&to=2026-11-22T10:30"
    );
    assert_eq!(query::parse(url.split_once('?').unwrap().1), pairs);
    assert_eq!(query::one(&pairs, "label"), Some("tpm.key:t-1"));
    assert_eq!(query::all(&pairs, "label").count(), 2);
    assert_eq!(query::url("/usage/", &[]), "/usage/");
    assert!(query::parse("").is_empty());
}

#[test]
fn 大きさは_1024_ごとの単位() {
    for (size, text) in [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1.0 KiB"),
        (1_587, "1.5 KiB"),
        (16_777_216, "16.0 MiB"),
    ] {
        assert_eq!(number::bytes(size), text);
    }
}
