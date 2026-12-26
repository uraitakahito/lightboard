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
    /// 置き場の縮め（古い画像を WebP にする。artifact-shelf 2.3.0 から）。初めの答えにだけ在る。縮めを持たない前の版の置き場では、
    /// 読めなかった訳になる。
    #[serde(default)]
    pub shrink: Option<Section<Shrink>>,
}

/// 縮めが進んでいないと見る長さ（前に縮めた時刻から 2 日）。
pub const SHRINK_STALE_MS: i64 = 2 * 24 * 60 * 60 * 1000;

/// 置き場の縮めの今（artifact-shelf の `GET /api/shrink`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shrink {
    pub enabled: bool,
    /// 今、縮めの回が走っている。
    #[serde(default)]
    pub running: bool,
    /// 縮め始める線（候補の大きさの合計）。
    pub threshold_bytes: i64,
    /// 今の候補（置いて日のたった、縮めていない png・jpg）の数と大きさ。
    pub pending_count: i64,
    pub pending_bytes: i64,
    /// これまでに縮めた数と、減った大きさ。
    pub shrunk_count: i64,
    pub saved_bytes: i64,
    /// 前に縮めた時刻。まだ縮めていなければ無い。
    pub last_shrunk_at: Option<i64>,
    /// 置き場が起きてから終えた、いちばん新しい回（起こし直すと無くなる）。
    pub last_run: Option<ShrinkRun>,
    /// 見立て（[`ShrinkState::judge`]。答えを組んだ時の時刻で）。
    pub state: ShrinkState,
}

/// 縮めの 1 回。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShrinkRun {
    pub finished_at: i64,
    pub shrunk: i64,
    pub skipped: i64,
    pub failed: i64,
    /// 見終える前に止めた訳（`time-limit`・`closing`・`db: …`・`spawn: …`・`wait: …`）。
    pub stopped: Option<String>,
}

/// 縮めの見立て。画面は、`Failed` と `Behind` を目立たせる。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShrinkState {
    /// 縮めを止めてある（設定）。
    Off,
    /// 前の回が落ちた（子が落ちた・DB や子の起こしの誤りで止まった）。
    Failed,
    /// 候補が線を越えているのに、回が走っておらず、2 日より長く縮めも回の終わりも無い（Mac が止まっていた・縮めが動かない）。
    Behind,
    /// 動いている（候補が線の下なら、縮めないのが正しい）。
    Fine,
}

impl ShrinkState {
    /// 見立てる。`now` は UNIX のミリ秒。前に縮めた時刻が古いだけでは目立たせない（縮めは候補が線を越えた時だけ動くので、
    /// 線の下なら何日も縮めないのが正しい）。古さは、前に縮めた時刻と前の回の終わりの遅い方から測る（置き場は線を越えると
    /// すぐ回を始めるので、走っている間と、越えた後に回が終わった時は黄にしない）。
    pub fn judge(shrink: &Shrink, now: i64) -> Self {
        let broke = |run: &ShrinkRun| {
            let stopped = run.stopped.as_deref();
            run.failed > 0 || stopped.is_some_and(|why| why != "time-limit" && why != "closing")
        };
        let finished = shrink.last_run.as_ref().map(|run| run.finished_at);
        let moved = shrink.last_shrunk_at.max(finished);
        let stale =
            !shrink.running && moved.is_none_or(|at| now.saturating_sub(at) > SHRINK_STALE_MS);
        match () {
            _ if !shrink.enabled => Self::Off,
            _ if shrink.last_run.as_ref().is_some_and(broke) => Self::Failed,
            _ if shrink.pending_bytes > shrink.threshold_bytes && stale => Self::Behind,
            _ => Self::Fine,
        }
    }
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
    /// URL の引数 `on` の値（CEO は書かない）。
    pub fn param(self) -> Option<&'static str> {
        match self {
            Self::ProductManager => None,
            Self::Review => Some("review"),
            Self::Tpm => Some("tpm"),
        }
    }

    /// 上流の字から。無い時と知らない字は、CEO（上流の既定）。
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
    /// CEO の返事を待つ物と、答えた物。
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
