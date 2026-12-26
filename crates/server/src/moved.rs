//! 前の URL からの送り。ページの画面の前の引数の名と、終わりの `/` の在る無しを、今の画面の URL へ 308 で送る
//! （置いたページや記録に残る link を、そのまま生かす）。時系列の画面（前の名は相関図）の前の URL（`/graph/network`・
//! callboard の `/actors`・`/graph/timeline` など）は送らない（CEO の決め。roster の t-u35f）。lightboard から外へ移した画面（Four Keys・使用量）は、移した先の
//! 画面（設定の link の頭）へ送る。
//!
//! 答えは控えさせない（`no-store`）: 308 は、断らなければブラウザがずっと覚え、「直近 7 日」が初めに開いた日の 7 日間のままになり、
//! 同じ port で前の版に戻しても、覚えた先へ行く。前の path は、残る link のために、別の物に使い直さない。
use lightboard_core::links::Links;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen;

/// ページの、送り手のセッションの引数の、前の名と今の名。
const OLD: &str = "actor";
const NEW: &str = "session";

/// four-keys-view へ移した、Four Keys の画面の path（終わりの `/` の在る無しとも）。下の道は、前の版でも画面でなかったので送らない。
const FOUR_KEYS: [&str; 2] = ["/four-keys/", "/four-keys"];

/// token-usage-view へ移した、使用量の画面の path（終わりの `/` の無い前の URL と、下の道も）。
const USAGE: &str = "/usage";

/// `path` と `search` が前の URL なら、今の URL。`links` は、外へ移した画面の送り先。
pub fn moved(path: &str, search: &str, links: &Links) -> Option<String> {
    if path == USAGE || path.starts_with("/usage/") {
        // 送り先の画面は `/` で、引数（期間・ラベル・CLI）は名も形も違い、知らない引数を断るので、引数は付けない。送り先が設定に
        // 無ければ、ほかの知らない道と同じ。
        let view = links.token_usage_view.as_deref()?;
        return Some(format!("{view}/"));
    }
    if FOUR_KEYS.contains(&path) {
        // 送り先の画面は `/` で、引数の名は前と同じなので、引数はそのまま付ける。送り先が設定に無ければ、ほかの知らない道と同じ。
        let view = links.four_keys_view.as_deref()?;
        return Some(match search {
            "" => format!("{view}/"),
            search => format!("{view}/?{search}"),
        });
    }
    let pairs = query::parse(search);
    let other = match path.strip_suffix('/') {
        Some(path) => path.to_owned(),
        None => format!("{path}/"),
    };
    let screen = Screen::parse(path).or_else(|| Screen::parse(&other))?;
    let renames = screen == Screen::Pages;
    let old = renames && query::one(&pairs, OLD).is_some();
    let to = screen.path();
    (old || to != path).then(|| {
        let pairs = if old { renamed(pairs) } else { pairs };
        query::url(&to, &pairs)
    })
}

/// 前の名の引数を、今の名にする。今の名も在れば、前の名の方を落とす。
fn renamed(mut pairs: Pairs) -> Pairs {
    let known = query::one(&pairs, NEW).is_some();
    pairs.retain(|(name, _)| !(known && name == OLD));
    for (name, _) in pairs.iter_mut().filter(|(name, _)| name == OLD) {
        NEW.clone_into(name);
    }
    pairs
}
