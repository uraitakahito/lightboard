//! 画面と、その URL の path。
//!
//! path は callboard の物を継ぐ（ほかの道具や、置いたページに書かれた URL を、そのまま生かす。盤面だけは、callboard に無い）。
//! 引数は、画面ごとに読む物が決まっていて、callboard と違う所が在る。server は、画面の path にだけ画面の HTML を返し、画面は、
//! 開いた path から何を出すかを決める。

/// 画面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    /// 入口。
    Home,
    /// 生きた盤面。
    Board,
    /// 相関図。
    Network,
    /// 使用量。
    Usage,
    /// Four Keys。
    FourKeys,
    /// メッセージの一覧。
    Messages,
    /// 課題の一覧。
    Tasks,
    /// 課題 1 つのやりとり（中は、課題の Key）。
    Task(String),
    /// ページの一覧。
    Pages,
}

const TASK: &str = "/messages/tasks/";

impl Screen {
    /// path の画面。画面でない path なら `None`。
    pub fn parse(path: &str) -> Option<Self> {
        Some(match path {
            "/" => Self::Home,
            "/board" => Self::Board,
            "/graph/network" => Self::Network,
            "/usage/" => Self::Usage,
            "/four-keys/" => Self::FourKeys,
            "/messages" => Self::Messages,
            "/messages/tasks" => Self::Tasks,
            "/pages/" => Self::Pages,
            _ => {
                let key = path.strip_prefix(TASK).filter(|key| is_task_key(key))?;
                Self::Task(key.to_owned())
            }
        })
    }

    /// 画面の path。
    pub fn path(&self) -> String {
        match self {
            Self::Home => "/".to_owned(),
            Self::Board => "/board".to_owned(),
            Self::Network => "/graph/network".to_owned(),
            Self::Usage => "/usage/".to_owned(),
            Self::FourKeys => "/four-keys/".to_owned(),
            Self::Messages => "/messages".to_owned(),
            Self::Tasks => "/messages/tasks".to_owned(),
            Self::Task(key) => format!("{TASK}{key}"),
            Self::Pages => "/pages/".to_owned(),
        }
    }
}

/// 課題の Key の形か（英数字と `-`・`_`。点は、メンバーの Key を分ける字なので入らない）。
pub fn is_task_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
