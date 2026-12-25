//! 組織の段: 現況の上下を、project の中より上まで結ぶための決まり。
//!
//! - 設定（`LIGHTBOARD_DIRECTOR_PROJECT`）で、上に立つ project を 1 つ名指す。その project の TPM の席が **Director** で、ほかの
//!   project の TPM の上に居る。Director と Auditor は、CEO（画面の上の人）の直下に居る。
//! - 設定が無ければ何もしない（上下は、今までどおり project の中だけ）。
//! - 名指した project に TPM が居ない時・名が誤っている時も、誤りにしない（ほかの TPM の上が無いだけ）。
//! - 誰が誰の上かは、居るセッションと設定から毎回決める（役の数や人の有る無しを固めない）。上の project を、後でメッセージを送る側
//!   （roster）がセッションのラベルで渡すようになっても、この決まりの結び方（[`Tier`] と上のメンバー）はそのまま使える。
use serde::{Deserialize, Serialize};

use crate::tasks::folder_name;

/// 組織の段の設定。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Org {
    /// 上に立つ project の名（設定の値のまま）。
    pub director: Option<String>,
}

impl Org {
    /// 組織の段を描くか（設定が在るか）。
    pub fn on(&self) -> bool {
        self.director.is_some()
    }

    /// `project`（記録の project の名。folder の名の `/` などを `-` にした物）が、上に立つ project か。
    pub fn is_director(&self, project: &str) -> bool {
        self.director
            .as_deref()
            .is_some_and(|name| same_project(project, name))
    }
}

/// CEO から見た段（組織の段を描く時だけ付く）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    /// 上に立つ project の TPM の席。CEO の直下で、ほかの project の TPM の上。
    Director,
    /// CEO の直下に、CEO の横に居る（Auditor）。
    BesideCeo,
}

/// 記録の project の名（`-home-ann-projects-engineering` など）が、設定の名を指すか。設定の名は、folder の名の全部か、最後の
/// 段（`engineering`）で書ける。設定の名も、記録と同じく `/` などを `-` にしてから比べる。
pub fn same_project(project: &str, name: &str) -> bool {
    let name = folder_name(name.trim_matches('/'));
    !name.is_empty() && (project == name || project.ends_with(&format!("-{name}")))
}
