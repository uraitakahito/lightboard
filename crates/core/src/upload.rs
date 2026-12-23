//! 画面から file を上げる前の確かめ。置き場も同じ決まりで見るが、送る前に訳を出すために、画面でも見る。
use crate::number::bytes;
use crate::pages::Files;
use crate::text::Text;

/// 上げられる物の、置き場での名（番号は、置き場が付ける）と、`Content-Type`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub name: String,
    pub media: String,
}

/// 名 `original`・大きさ `size` の file を、`files` の決まりで上げられるか。
pub fn check(files: &Files, original: &str, size: i64) -> Result<Ready, Text> {
    let (base, ext) = match original.rsplit_once('.') {
        Some((base, ext)) if !base.is_empty() => (base, ext.to_ascii_lowercase()),
        _ => (original, String::new()),
    };
    let Some(kind) = files.types.iter().find(|kind| kind.ext == ext) else {
        let known: Vec<&str> = files.types.iter().map(|kind| &*kind.ext).collect();
        return Err(Text::new("upload-extension").with("known", known.as_slice()));
    };
    if size == 0 {
        return Err(Text::new("upload-empty"));
    }
    if size > files.max_bytes {
        let (size, most) = (bytes(size), bytes(files.max_bytes));
        return Err(Text::new("upload-too-big")
            .with("size", size)
            .with("most", most));
    }
    Ok(Ready {
        name: format!("{}.{ext}", stem(base)),
        media: kind.media.clone(),
    })
}

/// 名の語。英小文字・数字・`-`・`_` のほかが続く所は `-` 1 つにし、64 字に切る（artifact-shelf の CLI と同じ作り方）。
fn stem(base: &str) -> String {
    let mut out = String::new();
    for c in base.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out
        .trim_start_matches(['-', '_'])
        .chars()
        .take(64)
        .collect();
    match out.trim_end_matches('-') {
        "" => "file".to_owned(),
        out => out.to_owned(),
    }
}
