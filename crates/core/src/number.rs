//! 数の字（どの言語でも同じ形）。額は 100 万分の 1 ドルで受ける。

/// 3 桁ごとに区切る（`12,345`）。
pub fn count(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 額をドルの小数 2 桁にする（`$1,234.56`。四捨五入）。
pub fn dollars(micro: i64) -> String {
    let cents = micro.max(0).saturating_add(5_000) / 10_000;
    format!("${}.{:02}", count(cents / 100), cents % 100)
}

/// トークンの数を千の単位にする（`225k`・`1,000k`。四捨五入）。
pub fn kilo(tokens: i64) -> String {
    format!("{}k", count(tokens.max(0).saturating_add(500) / 1_000))
}

/// 大きさ（`512 B`・`1.5 KiB`・`16.0 MiB`。四捨五入）。
pub fn bytes(size: i64) -> String {
    let size = size.max(0);
    let tenths = |unit: i64| {
        let n = size.saturating_mul(10).saturating_add(unit / 2) / unit;
        format!("{}.{}", count(n / 10), n % 10)
    };
    match size {
        0..1024 => format!("{size} B"),
        1024..1_048_576 => format!("{} KiB", tenths(1024)),
        _ => format!("{} MiB", tenths(1_048_576)),
    }
}
