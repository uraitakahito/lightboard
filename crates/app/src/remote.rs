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
    url: String,
    /// 待っている頼みの番号。
    waiting: Option<u64>,
    /// いちばん新しい答え。読み直している間も、前の答えを出し続ける。
    answer: Option<Result<T, Text>>,
}

impl<T: DeserializeOwned> Remote<T> {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            waiting: None,
            answer: None,
        }
    }

    /// 読む（読み直す）。待っていた頼みの答えは、もう使わない。
    pub fn fetch(&mut self, id: u64) -> Fetch {
        self.waiting = Some(id);
        Fetch {
            id,
            url: self.url.clone(),
        }
    }

    /// 答えを受ける。待っている頼みの番号でなければ、何もしない。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        if self.waiting != Some(id) {
            return;
        }
        self.waiting = None;
        self.answer = Some(match answer {
            Ok(body) => serde_json::from_slice(body).map_err(|_| Text::new("server-unreadable")),
            Err(failure) => Err(failure.why()),
        });
    }

    /// いちばん新しい答え（まだ無ければ `None`）。
    pub fn answer(&self) -> Option<&Result<T, Text>> {
        self.answer.as_ref()
    }

    /// 様子の名（`loading`・`ready`・`failed`）。
    pub fn state(&self) -> &'static str {
        match self.answer {
            None => "loading",
            Some(Ok(_)) => "ready",
            Some(Err(_)) => "failed",
        }
    }
}

impl Failure {
    fn why(&self) -> Text {
        match self {
            Self::Unreachable => Text::new("server-unreachable"),
            Self::Answered { status, body } => match serde_json::from_slice::<Problem>(body) {
                Ok(problem) => problem.why,
                Err(_) => Text::new("server-returned").with("status", *status),
            },
        }
    }
}
