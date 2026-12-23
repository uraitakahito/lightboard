//! 画面の字。訳の file（`locales/<言語>.ftl`。Fluent の書き方）から、鍵で引く。
//!
//! - 画面の code が引くのは [`t`]（差し込みの無い字）と [`t_with`]（差し込みの有る字）。**鍵は、いつも字（`"nav-home"`）で書く**。
//!   試験（`tests/locales.rs`）が、code の鍵と渡す変数の名を拾い、訳の file と突き合わせる。
//! - server が答えに書いた訳（[`Text`]）は [`text`] で組む。server の code の鍵も、同じ試験が突き合わせる。
//! - 引けない鍵は、`t`・`t_with` なら試験と手元で panic する（作りの誤り）。`text` では、鍵と値をそのまま出す（開いたままの画面が、
//!   版の新しい server の、知らない訳を受けることが在る）。
//! - 今の言語は、糸ごとに 1 つ持つ（画面は 1 本の糸で描く）。引いた字を画面の状態に持ち越さない（言語を替えても残るため）。
use std::cell::Cell;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use lightboard_core::text::{Arg, Text};

/// 画面の言語。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    /// どの言語も（切り替えに出す順）。
    pub const ALL: [Self; 2] = [Self::Ja, Self::En];

    /// id（`<html lang>` と cookie に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    /// id から。
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lang| lang.id() == id)
    }

    /// 切り替えに出す名（その言語自身の名。訳さない）。
    pub fn name(self) -> &'static str {
        match self {
            Self::Ja => "日本語",
            Self::En => "English",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Ja => include_str!("../locales/ja.ftl"),
            Self::En => include_str!("../locales/en.ftl"),
        }
    }
}

thread_local! {
    static LANG: Cell<Lang> = const { Cell::new(Lang::Ja) };
    /// 字を引く束（[`Lang::ALL`] の順）。
    static BUNDLES: [FluentBundle<FluentResource>; 2] = Lang::ALL.map(bundle);
}

/// 訳の file を読む。字は埋め込んだ物なので、読めなければ作りの誤り（panic）。
fn bundle(lang: Lang) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new(vec![lang.id().parse().expect("言語の名")]);
    // 差し込んだ値の前後に、向きを隔てる印（U+2068・U+2069）を入れない（font に無い字で、四角に描かれうる）。
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(_, errors)| panic!("{}.ftl を読めない: {errors:?}", lang.id()));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("{}.ftl の鍵が重なる: {errors:?}", lang.id()));
    bundle
}

/// 今の言語。
pub fn lang() -> Lang {
    LANG.with(Cell::get)
}

/// 今の言語を置く。
pub fn set(lang: Lang) {
    LANG.with(|now| now.set(lang));
}

/// 鍵 `key` の字（差し込みの無い字）。
pub fn t(key: &str) -> String {
    must(key, &FluentArgs::new())
}

/// 鍵 `key` の字に、`args`（変数の名と値）を差し込んだ物。
pub fn t_with<'a>(key: &str, args: impl IntoIterator<Item = (&'a str, FluentValue<'a>)>) -> String {
    must(key, &args.into_iter().collect())
}

fn must(key: &str, args: &FluentArgs<'_>) -> String {
    format(key, args).unwrap_or_else(|why| {
        debug_assert!(false, "{} の {key}: {why}", lang().id());
        key.to_owned()
    })
}

/// 長さ（ミリ秒）の字。大きい方から 2 つの単位まで（待っている長さを、ひと目で比べる物）。
pub fn lasted(millis: i64) -> String {
    let minutes = millis.max(0) / 60_000;
    let (hours, days) = (minutes / 60, minutes / (24 * 60));
    if days > 0 {
        t_with(
            "lasted-days",
            [("days", days.into()), ("hours", (hours % 24).into())],
        )
    } else if hours > 0 {
        t_with(
            "lasted-hours",
            [("hours", hours.into()), ("minutes", (minutes % 60).into())],
        )
    } else {
        t_with("lasted-minutes", [("minutes", minutes.into())])
    }
}

/// server が書いた訳。
pub fn text(text: &Text) -> String {
    match text {
        Text::Plain(text) => text.clone(),
        Text::Keyed { key, values } => {
            let args = values
                .iter()
                .map(|(name, value)| (name.as_str(), arg(value)))
                .collect();
            format(key, &args).unwrap_or_else(|_| text.to_string())
        }
    }
}

fn arg(value: &Arg) -> FluentValue<'static> {
    match value {
        Arg::Num(n) => FluentValue::from(*n),
        Arg::Str(text) => FluentValue::from(text.clone()),
        Arg::List { list } => FluentValue::from(list.join(&t("list-separator"))),
        Arg::Text(inner) => FluentValue::from(text(inner)),
    }
}

fn format(key: &str, args: &FluentArgs<'_>) -> Result<String, String> {
    BUNDLES.with(|bundles| {
        let bundle = &bundles[lang() as usize];
        let pattern = bundle
            .get_message(key)
            .and_then(|message| message.value())
            .ok_or("鍵が無い")?;
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(args), &mut errors);
        if errors.is_empty() {
            Ok(text.into_owned())
        } else {
            Err(format!("{errors:?}"))
        }
    })
}
