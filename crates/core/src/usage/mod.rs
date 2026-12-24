//! 使用量（セッションごとの、トークンの数と額）。まとめる計算と、`GET /api/usage` の答え。
pub mod labels;
pub mod long;
pub mod summary;

use serde::{Deserialize, Serialize};

use crate::period::Window;
use labels::Choices;
use summary::{Clis, Effort, Hour, Matrix, Summary};

/// `GET /api/usage` の答え。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// 集めた期間（時の境に揃えた後）。
    pub window: Window,
    /// 期間が無かったので、直近の [`crate::period::DEFAULT_DAYS`] 日で集めたか。
    pub defaulted: bool,
    /// castlist が読み始めた時刻（UNIX のミリ秒）。
    pub as_of: i64,
    /// 読んだ行の数。
    pub read: usize,
    /// 途中で止めた訳（全部を読めていれば無い）。
    pub cut: Option<Cut>,
    /// 集計（期間に行が 1 つも無ければ無い）。
    pub tables: Option<Tables>,
    /// セッションの最新の effort を引けたか。
    pub efforts: Efforts,
    /// 絞り込みの候補（引けなければ空）。
    pub choices: Choices,
    /// 行に出てきた CLI（CLI で絞る前の行で数える）。
    pub clis: Clis,
}

/// 使用量の集計（CLI で絞った後の行）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tables {
    pub summary: Summary,
    pub matrix: Matrix,
    /// effort ごと（額の大きい順）。
    pub efforts: Vec<Effort>,
    /// 時ごとの数（時の順。行の無い時は無い）。
    pub hours: Vec<Hour>,
}

/// 行を読むのを、途中で止めた訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cut {
    /// 行が多すぎた。
    Rows,
    /// 時間内に読み切れなかった。
    Time,
}

/// セッションの最新の effort を引けたか。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Efforts {
    /// みな引けた。
    All,
    /// 期間に稼働したセッションが多く、新しく登場した [`CANDIDATE_LIMIT`] セッションの分だけ引いた。
    Partial,
    /// 引けなかった。
    Unread,
}

/// 絞り込みの候補と effort を引くセッションの数の上限（castlist の 1 ページの上限）。
pub const CANDIDATE_LIMIT: i32 = 1000;
