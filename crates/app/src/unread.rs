//! 未読のページ: 初めて一覧を開いた時より後に置かれ、まだ開いていない物。ブラウザが覚える。
//!
//! 覚える名と形は callboard と同じ（始まりは ISO の時刻、開いたページは path の JSON の配列）。callboard の URL を継いだので、前に
//! callboard で付いた未読の印も、そのまま効く。
use std::collections::{HashSet, VecDeque};

use lightboard_core::{clock, period};

/// 覚える時の名（始まりの時刻と、開いたページ）。
pub const SINCE: &str = "callboard.pages.since";
pub const SEEN: &str = "callboard.pages.seen";

/// 覚えるページの数の上限（超えたら、古く開いた物から忘れる）。
const LIMIT: usize = 5_000;

#[derive(Default)]
pub struct Unread {
    /// これより後に置かれたページだけを数える（UNIX のミリ秒）。
    since: Option<i64>,
    /// 開いたページの path と、開いた順。
    seen: HashSet<String>,
    order: VecDeque<String>,
}

impl Unread {
    /// 覚えた物を消した（始まりは、次に一覧を開いた時になり、開いたページも忘れる）。
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// 始まりの時刻と、覚えている開いたページの数。
    pub fn kept(&self) -> (Option<i64>, usize) {
        (self.since, self.seen.len())
    }

    /// 覚えた物を戻す。開いたページは、今の物に足す（ほかのタブで開いた物も、ここに来る）。
    pub fn restore(&mut self, name: &str, value: &str) {
        match name {
            SINCE => self.since = period::parse(value).or(self.since),
            SEEN => {
                let paths: Vec<String> = serde_json::from_str(value).unwrap_or_default();
                for path in &paths {
                    self.see(path);
                }
            }
            _ => {}
        }
    }

    /// 一覧を開いた。初めてなら、覚える始まりの時刻を返す。
    pub fn begin(&mut self, now: i64) -> Option<String> {
        let first = self.since.is_none();
        self.since.get_or_insert(now);
        first.then(|| clock::iso(now))
    }

    /// ページを開いた。初めてなら `true`。
    pub fn see(&mut self, path: &str) -> bool {
        let new = !path.is_empty() && self.seen.insert(path.to_owned());
        if new {
            self.order.push_back(path.to_owned());
            if self.order.len() > LIMIT
                && let Some(old) = self.order.pop_front()
            {
                self.seen.remove(&old);
            }
        }
        new
    }

    /// 開いたページの、覚える時の字。
    pub fn seen(&self) -> String {
        serde_json::json!(self.order).to_string()
    }

    pub fn is(&self, path: &str, created_at: i64) -> bool {
        self.since.is_some_and(|since| created_at > since) && !self.seen.contains(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 初めて開いた時より後の_まだ開いていない物だけが未読() {
        let mut unread = Unread::default();
        assert!(!unread.is("/p/A/plan-1.html", 5), "まだ始まっていない");
        assert_eq!(
            unread.begin(10).as_deref(),
            Some("1970-01-01T00:00:00.010Z")
        );
        assert_eq!(unread.begin(20), None);
        assert!(!unread.is("/p/A/plan-1.html", 10));
        assert!(unread.is("/p/A/plan-2.html", 11));
        assert!(unread.see("/p/A/plan-2.html"));
        assert!(!unread.see("/p/A/plan-2.html"));
        assert!(!unread.is("/p/A/plan-2.html", 11));
    }

    #[test]
    fn 覚えた物に_ほかのタブの物を足す() {
        let mut unread = Unread::default();
        unread.see("a");
        unread.restore(SINCE, "2026-11-23T03:34:56.789Z");
        unread.restore(SINCE, "x");
        unread.restore(SEEN, r#"["b", "a"]"#);
        unread.restore(SEEN, "x");
        assert_eq!(unread.begin(20), None);
        assert_eq!(unread.seen(), r#"["a","b"]"#);
        let since = 1_795_404_896_789;
        assert!(unread.is("c", since + 1) && !unread.is("c", since));
    }

    #[test]
    fn 上限を超えたら_古く開いた物から忘れる() {
        let mut unread = Unread::default();
        unread.begin(0);
        for n in 0..=LIMIT {
            unread.see(&n.to_string());
        }
        assert!(unread.is("0", 1) && !unread.is("1", 1));
        assert_eq!(unread.order.len(), LIMIT);
    }
}
