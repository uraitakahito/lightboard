//! URL の引数（`?名=値&…`）を、名と値の並びで読み書きする。

pub type Pairs = Vec<(String, String)>;

/// 引数の字（頭の `?` は、在っても無くてもよい）を読む。空の値は、付けなかったのと同じに扱う。
pub fn parse(search: &str) -> Pairs {
    let search = search.strip_prefix('?').unwrap_or(search);
    form_urlencoded::parse(search.as_bytes())
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

/// 名 `name` の初めの値。
pub fn one<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    all(pairs, name).next()
}

/// 名 `name` の値（並びのまま）。
pub fn all<'a>(pairs: &'a [(String, String)], name: &str) -> impl Iterator<Item = &'a str> {
    pairs
        .iter()
        .filter(move |(n, _)| n == name)
        .map(|(_, value)| value.as_str())
}

/// `path` に引数を付けた URL（引数が無ければ `path` だけ）。
pub fn url(path: &str, pairs: &[(String, String)]) -> String {
    if pairs.is_empty() {
        return path.to_owned();
    }
    let query: Vec<String> = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    format!("{path}?{}", query.join("&"))
}

/// 値を % で包む（英数字と `-._~:` の外。`tpm.key:t-1` が、URL の中でもそのまま読める）。
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~:".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
