//! 組織の段: 現況の上下を、project の中より上まで結ぶための決まり（前の版の行のための設定）。
//!
//! - roster の役 `director` の者は、この設定が無くても Director（[`crate::board`]）。この設定は、役 `tpm` のまま上に立つ前の版の
//!   行のために残す。
//! - 設定（`LIGHTBOARD_DIRECTOR_PROJECT`）で、上に立つ project を 1 つ名指す。その project の TPM の席が **Director** で、ほかの
//!   project の TPM の上に居る。Director と Auditor・Managing Editor は、HUMAN（画面の上）の直下に居る。
//! - 設定が無ければ何もしない（上下は、今までどおり project の中だけ）。
//! - 名指した project に TPM が居ない時・名が誤っている時も、誤りにしない（ほかの TPM の上が無いだけ）。名が 2 つ以上の
//!   project に合う時（別の folder の最後の段が同じ）は、どちらが上か決められないので、Director を置かない。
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

    /// `folder`（セッションのラベル `tpm.project` の、TPM を起こした folder の path）が、上に立つ project か。
    pub fn is_director(&self, folder: &str) -> bool {
        self.director
            .as_deref()
            .is_some_and(|name| same_project(folder, name))
    }

    /// 居るセッションの folder（ラベル `tpm.project` の path）のうち、上に立つ project の物。合う folder が無いか、2 つ以上に
    /// 分かれれば無い（どちらが上か決められない）。
    pub fn director_folder<'a>(
        &self,
        folders: impl IntoIterator<Item = &'a str>,
    ) -> Option<&'a str> {
        let mut found = folders
            .into_iter()
            .filter(|folder| self.is_director(folder));
        let first = found.next()?;
        // 末の `/` は、合わせる時と同じく見ない。
        let same = |folder: &str| folder.trim_end_matches('/') == first.trim_end_matches('/');
        found.all(same).then_some(first)
    }
}

/// CEO から見た段（組織の段を描く時だけ付く）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    /// 上に立つ project の TPM の席。CEO の直下で、ほかの project の TPM の上。
    Director,
    /// HUMAN の直下に、HUMAN の横に居る（Auditor・Managing Editor）。
    BesideCeo,
}

/// folder の path（`/home/ann/projects/engineering` など）が、設定の名を指すか。設定の名は、folder の最後の段
/// （`engineering`）・path の全部・記録の project の名の形（`/` などを `-` にした物）のどれでも書ける。最後の段は `/` で切って
/// 比べる（`capture` は `web-capture` に合わない）。
pub fn same_project(folder: &str, name: &str) -> bool {
    let folder = folder.trim_end_matches('/');
    let name = name.trim_end_matches('/');
    if name.is_empty() || folder.is_empty() {
        return false;
    }
    if name.contains('/') {
        folder == name
    } else if name.starts_with('-') {
        folder_name(folder) == name
    } else {
        folder.rsplit('/').next() == Some(name)
    }
}
