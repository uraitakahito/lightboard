//! `GET /api/pages` の答え: 置き場（artifact-shelf）のページの一覧。時刻は UNIX のミリ秒。
use serde::{Deserialize, Serialize};

use crate::rows::{Batch, Row};
use crate::section::Section;
use crate::tasks::chip_label;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pages {
    pub pages: Vec<Page>,
    /// 続きの印（次の問いの `at`）。無ければ、これで終わり。
    pub next: Option<String>,
    /// `pages` のどれかを見た、レビューのページ（古い順）。
    pub reviews: Section<Vec<Review>>,
    /// 絞り込みの候補と、待ちの数。続きを聞いた答えには無い（初めの答えの物を使う）。
    pub counts: Option<Section<Counts>>,
    /// Key の file。project と Key を 1 つずつ選んだ、初めの答えにだけ在る。
    pub files: Option<Section<Files>>,
}

/// ページ 1 枚（本文は無い）。`path` で 1 つに決まる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// `/<project>/<Key>/<種類>-<番号>.html`。
    pub path: String,
    pub project: String,
    pub key: String,
    pub kind: String,
    /// 種類ごとの番号。
    pub n: String,
    /// 題の無いページは空。
    pub title: String,
    pub role: String,
    /// 書かずに置いたページは空。
    pub workspace: String,
    pub created_at: i64,
    pub sender: Option<Sender>,
    /// 返事を求めていないページには無い。
    pub reply: Option<Reply>,
    /// レビューの判定（`approve`・`concerns`・`reject`・`not-assessed`）。
    pub verdict: Option<String>,
    /// 見た物（レビューのページ）か、見てほしい物。置き場のページの path か、外の URL。
    pub targets: Vec<String>,
}

impl Row for Page {
    fn name(&self) -> (&str, &str) {
        (&self.path, "")
    }
}

impl Batch for Pages {
    type Row = Page;

    fn rows(&self) -> &[Page] {
        &self.pages
    }

    fn next(&self) -> Option<&str> {
        self.next.as_deref()
    }
}

/// 返事かレビューの印が書かれた知らせの中身（artifact-shelf のページの記録そのもの）の、後から替わる欄。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    path: String,
    asked_at: Option<String>,
    answered_at: Option<String>,
    waits_on: Option<String>,
    verdict: Option<String>,
    #[serde(default)]
    targets: Vec<String>,
}

impl Mark {
    /// 読んである行を、書かれた姿にする。
    pub fn apply(&self, rows: &mut [Page]) {
        let answered = self.answered_at.is_some();
        for row in rows.iter_mut().filter(|row| row.path == self.path) {
            row.reply = (answered || self.asked_at.is_some()).then(|| Reply {
                answered,
                on: Party::read(self.waits_on.as_deref()),
            });
            row.verdict.clone_from(&self.verdict);
            row.targets.clone_from(&self.targets);
        }
    }

    /// 判定を書いた印なら、見たページごとのレビュー。
    pub fn reviews(&self) -> impl Iterator<Item = Review> {
        let judged = self.targets.iter().filter(|_| self.verdict.is_some());
        judged.map(|target| Review {
            target: target.clone(),
            path: self.path.clone(),
            verdict: self.verdict.clone(),
        })
    }
}

/// 送り手。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sender {
    /// 送り手が書いた、付随する id。
    pub reference: String,
    /// castlist が答えたセッション。確かめられなかった送り手には無い。
    pub session: Option<Session>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
}

/// 返事の状態。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub answered: bool,
    pub on: Party,
}

/// 返事を待つ相手。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Party {
    ProductManager,
    /// レビューのメンバー。
    Review,
    Tpm,
}

impl Party {
    /// URL の引数 `on` の値（Product Manager は書かない）。
    pub fn param(self) -> Option<&'static str> {
        match self {
            Self::ProductManager => None,
            Self::Review => Some("review"),
            Self::Tpm => Some("tpm"),
        }
    }

    /// 上流の字から。無い時と知らない字は、Product Manager（上流の既定）。
    pub fn read(text: Option<&str>) -> Self {
        match text {
            Some("review") => Self::Review,
            Some("tpm") => Self::Tpm,
            _ => Self::ProductManager,
        }
    }
}

/// ページ `target` を見た、レビューのページ `path`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub target: String,
    pub path: String,
    pub verdict: Option<String>,
}

/// 待ちの数と、絞り込みの候補。数は、絞りに関わらず置き場の全部。候補は、上流が数を切ることがある。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// Product Manager の返事を待つ物と、答えた物。
    pub waiting: i64,
    pub answered: i64,
    pub review_waiting: i64,
    /// TPM に上げて、まだ決まっていない物。
    pub escalated: i64,
    pub verdicts: Vec<Choice>,
    /// 値はセッションの id で、`note` が名。
    pub senders: Vec<Choice>,
    pub roles: Vec<Choice>,
    /// `note` は、そこで置かれた Key。
    pub workspaces: Vec<Choice>,
    pub kinds: Vec<Choice>,
    pub keys: Vec<Choice>,
    pub projects: Vec<Choice>,
}

/// 絞り込みの候補 1 つと、そのページの数。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub value: String,
    pub count: i64,
    pub note: Option<String>,
}

/// Key の file（新しい順）と、上げられる物の決まり。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    pub files: Vec<File>,
    /// これより古い file が在る。
    pub cut: bool,
    pub types: Vec<FileType>,
    pub max_bytes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    /// `/<project>/<Key>/files/<語>-<番号>.<拡張子>`。
    pub path: String,
    /// `<語>-<番号>.<拡張子>`。
    pub name: String,
    /// `Content-Type`。
    pub media: String,
    pub size: i64,
    pub role: String,
    pub created_at: i64,
    pub sender: Option<Sender>,
}

impl File {
    pub fn is_image(&self) -> bool {
        self.media.starts_with("image/")
    }

    /// 同じ Key のページから参照する時の、相対の path。
    pub fn reference(&self) -> String {
        format!("files/{}", self.name)
    }
}

/// 上げられる拡張子（`.` は無い）と、その `Content-Type`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileType {
    pub ext: String,
    pub media: String,
}

/// ページの path を分けた物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address<'a> {
    pub project: &'a str,
    pub key: &'a str,
    pub kind: &'a str,
    pub n: &'a str,
}

impl<'a> Address<'a> {
    /// `/<project>/<Key>/<種類>-<番号>.html` を読む（決まりは artifact-shelf と同じ）。形が違えば無い。
    pub fn parse(path: &'a str) -> Option<Self> {
        let mut parts = path.strip_prefix('/')?.split('/');
        let (project, key, file) = (parts.next()?, parts.next()?, parts.next()?);
        let (kind, n) = file.strip_suffix(".html")?.rsplit_once('-')?;
        let fits = parts.next().is_none()
            && is_segment(project)
            && is_segment(key)
            && is_kind(kind)
            && is_number(n);
        fits.then_some(Self {
            project,
            key,
            kind,
            n,
        })
    }

    /// `project` の `key` の行に出す、短い名。違う所だけを足す（`plan-1`・`A-1/plan-1`・`p/A-1/plan-1`）。
    pub fn label(&self, project: &str, key: &str) -> String {
        let name = format!("{}-{}", self.kind, self.n);
        match (self.project == project, self.key == key) {
            (true, true) => name,
            (true, false) => format!("{}/{name}", self.key),
            _ => format!("{}/{}/{name}", self.project, self.key),
        }
    }
}

/// 見た物（置き場のページの path か、外の URL）の、`project` の `key` の行に出す名。
pub fn link_label(target: &str, project: &str, key: &str) -> String {
    match Address::parse(target) {
        Some(page) => page.label(project, key),
        None => chip_label(target).unwrap_or_else(|| target.to_owned()),
    }
}

/// URL の 1 段になる字（project・Key）か: 英数字と `.`・`_`・`-` で 255 字まで。`.` と `..` は除く。
pub fn is_segment(text: &str) -> bool {
    (1..=255).contains(&text.len())
        && text != "."
        && text != ".."
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// file を置ける project と Key か（`api` は、置き場の API の path と重なる）。
pub fn takes_files(project: &str, key: &str) -> bool {
    is_segment(project) && is_segment(key) && project != "api"
}

fn is_kind(text: &str) -> bool {
    text.len() <= 32
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_number(text: &str) -> bool {
    (1..=18).contains(&text.len())
        && !text.starts_with('0')
        && text.bytes().all(|b| b.is_ascii_digit())
}
