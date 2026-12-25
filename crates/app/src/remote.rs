//! server から読む物 1 つの、頼みと答え。画面は HTTP を持たず、頼みを出して、答えを渡される。
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;
use serde::de::DeserializeOwned;

/// 読みの頼み。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    /// 答えを渡す時に添える番号。
    pub id: u64,
    /// path と引数（`/api/home`）。
    pub url: String,
}

/// 読めなかった訳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// server に届かない。
    Unreachable,
    /// server が 2xx でない答えを返した。
    Answered { status: u16, body: Vec<u8> },
}

/// 読む物 1 つ。
#[derive(Clone, Debug)]
pub struct Remote<T> {
    /// 読んでいる（読んだ）URL。
    url: String,
    /// 待っている頼みの番号。
    waiting: Option<u64>,
    /// この URL の、いちばん新しい読めた答え。読み直している間も、読み直しに失敗しても、残す。
    data: Option<T>,
    /// いちばん新しい読みに失敗した訳。
    failed: Option<Text>,
}

impl<T> Default for Remote<T> {
    fn default() -> Self {
        Self {
            url: String::new(),
            waiting: None,
            data: None,
            failed: None,
        }
    }
}

impl<T: DeserializeOwned> Remote<T> {
    /// `url` を読む（読み直す）。待っていた頼みの答えは、もう使わない。前と違う URL なら、前の答えを消す（ほかの物の答えを、
    /// 新しい題の下に出さない）。
    pub fn fetch(&mut self, id: u64, url: &str) -> Fetch {
        if self.url != url {
            *self = Self {
                url: url.to_owned(),
                ..Self::default()
            };
        }
        self.waiting = Some(id);
        Fetch {
            id,
            url: url.to_owned(),
        }
    }

    /// 答えを残したまま、読む先を `url` に替える（同じ物の、別の URL）。
    pub fn rename(&mut self, url: &str) {
        url.clone_into(&mut self.url);
    }

    /// 答えを受ける。待っている頼みの番号でなければ、何もしない。読めた答えを受けたら `true`。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> bool {
        if self.waiting != Some(id) {
            return false;
        }
        self.waiting = None;
        let read = match answer {
            Ok(body) => serde_json::from_slice(body).map_err(|_| Text::new("server-unreadable")),
            Err(failure) => Err(failure.why()),
        };
        match read {
            Ok(data) => (self.data, self.failed) = (Some(data), None),
            Err(why) => self.failed = Some(why),
        }
        self.failed.is_none()
    }

    /// 読めた答え。
    pub fn data(&self) -> Option<&T> {
        self.data.as_ref()
    }

    /// 読めた中身を、替えるために（読めていなければ無い）。
    pub fn data_mut(&mut self) -> Option<&mut T> {
        self.data.as_mut()
    }

    /// いちばん新しい読みに失敗した訳。
    pub fn failed(&self) -> Option<&Text> {
        self.failed.as_ref()
    }

    /// 様子の名（`loading`・`ready`・`failed`。まだ頼んでいなければ空）。
    pub fn state(&self) -> &'static str {
        match self {
            Self {
                waiting: Some(_), ..
            } => "loading",
            Self {
                failed: Some(_), ..
            } => "failed",
            Self { data: Some(_), .. } => "ready",
            _ => "",
        }
    }
}

impl Failure {
    pub fn why(&self) -> Text {
        match self {
            Self::Unreachable => Text::new("server-unreachable"),
            Self::Answered { status, body } => match serde_json::from_slice::<Problem>(body) {
                Ok(problem) => problem.why,
                Err(_) => Text::new("server-returned").with("status", *status),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 読む先が替わったら_前の答えを消し_同じなら残す() {
        let mut remote = Remote::<u32>::default();
        assert_eq!(remote.state(), "");
        remote.fetch(1, "/api/a");
        remote.answered(1, &Ok(b"7".to_vec()));
        remote.fetch(2, "/api/a");
        assert_eq!((remote.data(), remote.state()), (Some(&7), "loading"));
        remote.answered(2, &Err(Failure::Unreachable));
        assert_eq!((remote.data(), remote.state()), (Some(&7), "failed"));

        remote.fetch(3, "/api/b");
        assert_eq!((remote.data(), remote.failed()), (None, None));
        // 前の読む先の答えが、遅れて届いた。
        remote.answered(2, &Ok(b"8".to_vec()));
        assert_eq!((remote.data(), remote.state()), (None, "loading"));
        remote.answered(3, &Err(Failure::Unreachable));
        assert_eq!((remote.data(), remote.state()), (None, "failed"));
        // 読めたら、訳は消える。
        remote.fetch(4, "/api/b");
        remote.answered(4, &Ok(b"9".to_vec()));
        assert_eq!((remote.data(), remote.failed()), (Some(&9), None));
    }
}
