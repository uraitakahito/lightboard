//! ページの画面: 置き場（artifact-shelf）のページの一覧と、絞り込みの列と、開いたページ。
use std::collections::{BTreeMap, HashMap};

use egui::{
    Color32, EmbeddedView, Frame, Id, Margin, Panel, Rect, RichText, Sense, Stroke, TextStyle,
    TextWrapMode, Ui, UiBuilder, pos2,
};
use lightboard_core::clock;
use lightboard_core::links::Links;
use lightboard_core::number::{bytes, count};
use lightboard_core::pages::{
    Address, Choice, Counts, Mark, Page, Pages, Party, Reply, Review, Sender, Shrink, ShrinkState,
    link_label, takes_files,
};
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde::Deserialize;

use crate::app::Effect;
use crate::feed::{Feed, Sift, Words};
use crate::files::Shelf;
use crate::i18n::{t, t_with, text};
use crate::link::{Follow, act, choice, link, link_as};
use crate::parts::{find, heading, loosely_marked, note, side};
use crate::remote::Failure;
use crate::theme::{Colors, colors};
use crate::unread::{SEEN, SINCE, Unread};

/// 候補がこれより多い組は、頭の [`HEAD`] 件だけを出して、残りを畳む。
const FOLD: usize = 10;
const HEAD: usize = 5;
/// 一覧と、開いたページを横に並べる幅。これより狭ければ、開いたページだけを出す。
const BESIDE: f32 = 700.0;
/// 横に並べた時の、一覧の幅の下限。
const LIST: f32 = 320.0;

/// 本文の枠の所の印（枠の中身は、ブラウザが描く。`frame.rs`）。
pub const BODY: &str = "page-body";

/// 聞く知らせの名。`message` は、名の無い知らせ（ページが置かれた）に、ブラウザが付ける名。後の 2 つは、返事の状態と、レビューの
/// 印が書かれた時の物。
pub const PLACED: &str = "message";
pub const MARKED: [&str; 2] = ["reply", "review"];
/// file が置かれた知らせの名。
pub const FILED: &str = "file";

/// file が置かれた知らせの中身の、使う欄。
#[derive(Deserialize)]
struct Filed {
    project: String,
    key: String,
}

/// ページの画面の状態。
#[derive(Default)]
pub struct Screen {
    pub feed: Feed<Pages>,
    pub unread: Unread,
    view: View,
    /// 絞り込みの候補と待ちの数。絞りを替えて読み直している間も、選べるように残す。
    counts: Option<Counts>,
    /// いちばん新しい読みで、候補だけが読めなかった訳。
    uncounted: Option<Text>,
    /// 読んだ行のページを見た、レビュー（鍵は、見られたページの path）。
    reviews: HashMap<String, Vec<Review>>,
    /// レビューが読めなかった訳（頭の行の分と、続きの行の分）。
    unreviewed: [Option<Text>; 2],
    /// 探す欄に打っている字。
    typed: String,
    /// 畳みを開いた組と、その中で候補を探す字。
    unfolded: BTreeMap<&'static str, String>,
    /// 続きを待つ間に来た印の知らせ（続きの答えは、知らせより前の姿のことがある）。
    marks: Vec<Mark>,
    /// 幅が足りず、一覧の代わりに、開いたページを出す。
    alone: bool,
    /// 選んだ Key の file。
    pub shelf: Shelf,
}

/// 絞りと、開いたページ（空の値と、知らない引数・値は落としてある）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct View(Pairs);

impl View {
    /// 引数の名（URL に出す順）。
    const NAMES: [&str; 11] = [
        "project",
        "key",
        "kind",
        "role",
        "workspace",
        "q",
        "reply",
        "on",
        "verdict",
        "session",
        "open",
    ];

    fn read(query: &Pairs) -> Self {
        let replied = query::one(query, "reply").is_some_and(is_reply);
        Self(query::pick(query, &Self::NAMES, |name, value| match name {
            "reply" => is_reply(value),
            // 待ちの相手は、返事の状態と組の時だけ。
            "on" => replied && Party::read(Some(value)).param().is_some(),
            "verdict" => verdict(value).is_some(),
            "open" => Address::parse(value).is_some(),
            _ => true,
        }))
    }

    fn get(&self, name: &str) -> Option<&str> {
        query::one(&self.0, name)
    }

    /// 引数を替えた物。開いたページは、そのまま。
    fn with(&self, changes: &[(&str, Option<&str>)]) -> Self {
        Self(query::with(&self.0, &Self::NAMES, changes))
    }

    /// `path` のページを開いた（`None` なら閉じた）物。
    fn opening(&self, path: Option<&str>) -> Self {
        Self(query::with(&self.0, &Self::NAMES, &[("open", path)]))
    }

    /// 絞りだけ（開いたページを除いた物）。
    fn search(&self) -> Pairs {
        self.opening(None).0
    }

    /// 絞りをみな外した物（開いたページは残す）。
    fn cleared(&self) -> Self {
        let kept = |name: &str, _: &str| name == "open";
        Self(query::pick(&self.0, &Self::NAMES, kept))
    }

    fn href(&self) -> String {
        query::url(&PageScreen::Pages.path(), &self.0)
    }
}

fn is_reply(value: &str) -> bool {
    matches!(value, "waiting" | "answered")
}

/// 判定の名。知らない判定なら無い。
fn verdict(value: &str) -> Option<String> {
    Some(match value {
        "approve" => t("verdict-approve"),
        "concerns" => t("verdict-concerns"),
        "reject" => t("verdict-reject"),
        "not-assessed" => t("verdict-not-assessed"),
        _ => return None,
    })
}

pub fn verdict_name(value: &str) -> String {
    verdict(value).unwrap_or_else(|| value.to_owned())
}

pub fn verdict_color(colors: &Colors, value: &str) -> Color32 {
    match value {
        "approve" => colors.good,
        "concerns" => colors.warn,
        "reject" => colors.bad,
        _ => colors.mute,
    }
}

fn reply_name(reply: Reply) -> String {
    match (reply.answered, reply.on) {
        (false, Party::ProductManager) => t("reply-waiting"),
        (true, Party::ProductManager) => t("reply-answered"),
        (false, Party::Review) => t("reply-review-waiting"),
        (true, Party::Review) => t("reply-reviewed"),
        (false, Party::Tpm) => t("reply-escalated"),
        (true, Party::Tpm) => t("reply-decided"),
    }
}

/// 人が決めるのを待っているページの色。
fn alarm(colors: &Colors, reply: Option<Reply>) -> Option<Color32> {
    match reply? {
        Reply {
            answered: false,
            on: Party::ProductManager,
        } => Some(colors.warn),
        Reply {
            answered: false,
            on: Party::Tpm,
        } => Some(colors.bad),
        _ => None,
    }
}

/// 絞り込みの候補 1 つ。
struct Pick<'a> {
    label: String,
    /// 件数（分からなければ空）。
    count: String,
    selected: bool,
    /// 押すと替える引数。
    changes: Vec<(&'a str, Option<&'a str>)>,
}

impl Screen {
    /// URL の引数が替わった。
    pub fn moved(&mut self, query: &Pairs) {
        let view = View::read(query);
        if view.search() == self.view.search() {
            // 開くページを替えただけなら、一覧はそのまま。
            self.view = view;
            return;
        }
        // 探す字が替わらないなら、打ちかけの字を残す。
        let typed = if view.get("q") == self.view.get("q") {
            std::mem::take(&mut self.typed)
        } else {
            view.get("q").unwrap_or_default().to_owned()
        };
        *self = Self {
            typed,
            view,
            counts: self.counts.take(),
            unfolded: std::mem::take(&mut self.unfolded),
            unread: std::mem::take(&mut self.unread),
            shelf: std::mem::take(&mut self.shelf).next(),
            ..Self::default()
        };
    }

    /// 頭を読む URL。
    pub fn url(&self) -> String {
        query::url("/api/pages", &self.view.search())
    }

    /// 続きを読む URL（今、読む時なら）。一覧を描いていない間は、足が見えているかが替わらないので、聞かない。
    pub fn more_url(&self) -> Option<String> {
        if self.alone {
            return None;
        }
        let next = self.feed.wanted()?;
        let mut pairs = self.view.search();
        pairs.push(("at".to_owned(), next.to_owned()));
        Some(query::url("/api/pages", &pairs))
    }

    /// 読みの答えを受ける。頭を読めたら `true`。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> bool {
        let needle = self.local().to_owned();
        let read = self
            .feed
            .answered(id, answer, &sift(&needle, &fits(&needle)));
        if read.first
            && let Some(fresh) = self.feed.first.data()
        {
            // 読めなかった時は、前の候補を残す（消すと、返事待ちが 0 件に見える）。
            match &fresh.counts {
                Some(Section::Ready(counts)) => {
                    self.counts = Some(counts.clone());
                    self.uncounted = None;
                }
                Some(Section::Failed(why)) => self.uncounted = Some(why.clone()),
                None => {}
            }
            if let Some(Section::Ready(files)) = &fresh.files {
                self.shelf.learn(files);
            }
            self.unreviewed[0] = reviewed(&mut self.reviews, fresh);
            if self.feed.more.data().is_none() {
                // 頭から読み直して、続きの行は無くなった。
                self.unreviewed[1] = None;
            }
        }
        if read.more {
            if let Some(more) = self.feed.more.data() {
                // その次の続きが読めても、前の続きの行の分は、読めていないまま。
                let failed = reviewed(&mut self.reviews, more);
                self.unreviewed[1] = failed.or(self.unreviewed[1].take());
            }
            for mark in std::mem::take(&mut self.marks) {
                self.mark(&mark);
            }
        }
        read.first
    }

    /// 印の知らせの中身を受ける。読み直すのは頭だけなので、その先の行の印は、ここで替える。
    pub fn heard(&mut self, data: &str) {
        // 読めない中身は、読み直しに任せる。
        if let Ok(mark) = serde_json::from_str::<Mark>(data) {
            self.mark(&mark);
            if self.feed.more.state() == "loading" {
                self.marks.push(mark);
            }
        }
    }

    fn mark(&mut self, mark: &Mark) {
        mark.apply(self.feed.rows_mut());
        for review in mark.reviews() {
            let seen = self.reviews.entry(review.target.clone()).or_default();
            match seen.iter_mut().find(|each| each.path == review.path) {
                Some(each) => *each = review,
                None => seen.push(review),
            }
        }
    }

    /// file が置かれた知らせの中身 `data` は、今、選んでいる Key の物か。
    pub fn filed(&self, data: &str) -> bool {
        let filed = serde_json::from_str::<Filed>(data).ok();
        filed.is_some_and(|filed| self.folder() == Some((&filed.project, &filed.key)))
    }

    /// file を上げる先の、選んでいる project と Key（1 つずつ選び、置き場が file を受ける時だけ）。
    fn folder(&self) -> Option<(&str, &str)> {
        let folder = (self.view.get("project")?, self.view.get("key")?);
        takes_files(folder.0, folder.1).then_some(folder)
    }

    /// 手元の file を選んだ（落とした）。中身を読むなら `true`。上げる先の Key が決まっていない画面では、何もしない。
    /// `left` は、一緒に落とした、受けない file の数。
    pub fn chosen(&mut self, id: u64, file: (&str, i64), left: usize) -> bool {
        !self.alone && self.folder().is_some() && self.shelf.chosen(id, file, left)
    }

    /// 頭を読んでいるか。
    pub fn loading(&self) -> bool {
        self.feed.first.state() == "loading"
    }

    /// 打った字が、今の URL の探す字と違う（まだ全部からは探していない）なら、その字。
    fn local(&self) -> &str {
        let typed = self.typed.trim();
        let applied = self.view.get("q").unwrap_or_default();
        if typed == applied { "" } else { typed }
    }

    /// tab の題。返事待ちの数と、タブが隠れた時刻（`away`）より後に置かれた数を、頭に出す。
    pub fn title(&self, away: Option<i64>) -> String {
        let name = t("nav-pages");
        let title = match self.counts.as_ref().map_or(0, |counts| counts.waiting) {
            0 => name,
            n => {
                let waiting = t_with("pages-waiting", [("count", count(n).into())]);
                format!("{waiting} ・ {name}")
            }
        };
        let placed = away.map_or(0, |away| {
            let rows = self.feed.rows().iter();
            rows.filter(|page| page.created_at > away).count()
        });
        match placed {
            0 => title,
            n => format!("({n}) {title}"),
        }
    }

    /// 開いたページを、読んだ物にする。返すのは、ブラウザに覚えさせる名と値。
    pub fn remember(&mut self, now: i64) -> Vec<(&'static str, String)> {
        let since = self.unread.begin(now).map(|since| (SINCE, since));
        let opened = self.view.get("open");
        let new = opened.is_some_and(|path| self.unread.see(path));
        let seen = new.then(|| (SEEN, self.unread.seen()));
        since.into_iter().chain(seen).collect()
    }

    /// 絞り込みの列。
    pub fn filters(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        side(ui, "pages-filters", |ui| {
            if let Some(why) = &self.uncounted {
                ui.label(RichText::new(text(why)).color(colors(ui).bad));
            }
            let Some(counts) = &self.counts else {
                return;
            };
            let (view, unfolded) = (&self.view, &mut self.unfolded);
            let replies = replies(counts).map(|(reply, n)| Pick {
                label: reply_name(reply),
                count: count(n),
                selected: is_on(view, reply),
                changes: reply_changes(reply).to_vec(),
            });
            let replies = replies.into_iter().filter(|o| o.count != "0" || o.selected);
            group(ui, view, unfolded, "reply", replies.collect(), follow);
            let same = |c: &Choice| c.value.clone();
            // 名で選ぶ物（送り手）は、値が id。添えて分かる物（workspace の Key）は、値の後に出す。
            let named = |c: &Choice| c.note.clone().unwrap_or_else(|| c.value.clone());
            let noted = |c: &Choice| match &c.note {
                Some(note) => format!("{} ・ {note}", c.value),
                None => c.value.clone(),
            };
            let verdicts = |c: &Choice| verdict_name(&c.value);
            type Label<'a> = &'a dyn Fn(&Choice) -> String;
            let groups: [(&str, &[Choice], Label<'_>); 7] = [
                ("verdict", &counts.verdicts, &verdicts),
                ("session", &counts.senders, &named),
                ("role", &counts.roles, &same),
                ("workspace", &counts.workspaces, &noted),
                ("kind", &counts.kinds, &same),
                ("key", &counts.keys, &same),
                ("project", &counts.projects, &same),
            ];
            for (name, choices, label) in groups {
                let options = options(view, name, choices, label, self.feed.rows());
                group(ui, view, unfolded, name, options, follow);
            }
        });
    }

    /// 開いたページを、一覧の横に出す。横に並ばない幅なら、出さない（[`Self::show`] が、一覧の代わりに出す）。
    pub fn beside(&mut self, ui: &mut Ui, links: Option<&Links>, follow: &mut Vec<Follow>) {
        let width = ui.available_width();
        let open = self.view.get("open");
        self.alone = open.is_some() && width < BESIDE;
        if let Some(path) = open
            && !self.alone
        {
            // 下に透かしの余白を取る（開いたページの終わりの行が、窓の右下の透かしの下に入らないように）。
            let frame = crate::mark::roomy(egui::Frame::side_top_panel(ui.style()));
            Panel::right("pages-open")
                .frame(frame)
                .default_size(width * 0.6)
                .size_range(LIST..=width - LIST)
                .show(ui, |ui| self.opened(ui, path, links, follow));
        }
    }

    /// 開いたページ。
    fn opened(&self, ui: &mut Ui, path: &str, links: Option<&Links>, follow: &mut Vec<Follow>) {
        // 置き場の URL がまだ読めていない時に、盤が字の幅まで縮んだままにならないようにする。
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            let list = self.view.opening(None).href();
            link(ui, &t("pages-close"), &list, follow);
            if let Some(links) = links {
                let href = format!("{}{path}", links.artifact_shelf);
                // 外の URL なので、押すと新しいタブで開く。
                link(ui, &t("pages-open-tab"), &href, follow);
            }
            ui.label(path);
        });
        if links.is_some() {
            ui.add(EmbeddedView::new(Id::unique(BODY)));
        }
    }

    /// 開いたページの path。
    pub fn open(&self) -> Option<&str> {
        self.view.get("open")
    }

    /// 描く。`cut` は、新着の知らせが切れているか。頭を読み直すなら `true`。
    pub fn show(
        &mut self,
        ui: &mut Ui,
        cut: bool,
        links: Option<&Links>,
        follow: &mut Vec<Follow>,
        effects: &mut Vec<Effect>,
    ) -> bool {
        if let Some(path) = self.view.get("open").filter(|_| self.alone) {
            self.opened(ui, path, links, follow);
            return false;
        }
        self.toolbar(ui, follow);
        // 縮めの今。読めない時は出さない（置き場ごと応えない時は一覧が訳を出す。縮めを持たない前の版の置き場と、縮めの道だけが
        // 落ちた時は、どこにも出さない）。
        let shrink = self
            .feed
            .first
            .data()
            .and_then(|first| first.shrink.as_ref());
        if let Some(Section::Ready(shrink)) = shrink {
            shrink_line(ui, shrink);
        }
        let files = self
            .feed
            .first
            .data()
            .and_then(|first| first.files.as_ref());
        match (files, self.view.get("project"), self.view.get("key")) {
            (Some(Section::Ready(files)), Some(project), Some(key)) => {
                let folder = (project, key);
                self.shelf.show(ui, folder, files, links, follow, effects);
            }
            (Some(Section::Failed(why)), ..) => {
                let why = t_with("files-unread", [("why", text(why).into())]);
                ui.label(RichText::new(why).color(colors(ui).bad));
            }
            _ => {}
        }
        let folder = self.view.get("project").zip(self.view.get("key"));
        self.shelf.over(ui, folder.map(|(_, key)| key));
        if let Some(folder) = folder {
            self.shelf.dialog(ui, folder, effects);
        }
        let needle = self.local().to_owned();
        self.feed.settle(&sift(&needle, &fits(&needle)));
        if !needle.is_empty() {
            let all = count(self.feed.rows().len() as i64);
            let shown = count(self.feed.shown() as i64);
            let text = t_with(
                "pages-sifted",
                [("all", all.into()), ("shown", shown.into())],
            );
            note(ui, text);
        }
        if let Some(why) = self.unreviewed.iter().flatten().next() {
            let why = t_with("pages-unreviewed", [("why", text(why).into())]);
            ui.label(RichText::new(why).color(colors(ui).bad));
        }
        let words = Words {
            empty: t("pages-empty"),
            end: t("pages-end"),
        };
        let mut rows = Rows {
            view: &self.view,
            needle: self.typed.trim(),
            reviews: &self.reviews,
            unread: &self.unread,
            follow,
        };
        let draw = |ui: &mut Ui, page: &Page, _: Id| rows.row(ui, page);
        self.feed.show(ui, cut, &words, draw)
    }

    /// その場の絞りで見えている行の、いちばん上の未読のページと、未読の数。
    fn next_unread(&self) -> Option<(&str, i64)> {
        let fits = fits(self.local());
        let unread = |page: &&Page| fits(page) && self.unread.is(&page.path, page.created_at);
        let mut rows = self.feed.rows().iter().filter(unread);
        let next = rows.next()?;
        Some((&next.path, 1 + rows.count() as i64))
    }

    /// 上の帯: 探す欄・待ちの数・絞りを外す。
    fn toolbar(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        ui.horizontal_wrapped(|ui| {
            // 収まらない link は、語の途中で折らずに、まるごと次の行へ送る。
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            let view = &self.view;
            if find(ui, "find", t("pages-find"), &mut self.typed) {
                let q = Some(self.typed.trim()).filter(|q| !q.is_empty());
                follow.push(Follow::Go(view.with(&[("q", q)]).href()));
            }
            let counts = self.counts.iter().flat_map(replies);
            for (reply, n) in counts.filter(|(reply, n)| !reply.answered && *n > 0) {
                // ほかの絞りを外して、その待ちの全部を出す。もう出していれば、待ちの絞りを外す。
                let only = view.cleared().with(&reply_changes(reply));
                let on = only == *view;
                let next = if on { view.cleared() } else { only };
                let about = if on {
                    t("pages-waits-off")
                } else {
                    t("pages-waits-only")
                };
                let label = format!("{} {}", reply_name(reply), count(n));
                let ink = alarm(colors(ui), Some(reply)).unwrap_or(colors(ui).accent);
                let label = RichText::new(label).color(ink);
                let button = ui.selectable_label(on, label).on_hover_text(about);
                act(&button, &next.href(), follow);
            }
            if let Some((next, left)) = self.next_unread() {
                let label = t_with("pages-next-unread", [("count", count(left).into())]);
                let next = view.opening(Some(next)).href();
                link(ui, &label, &next, follow);
            }
            let cleared = view.cleared();
            if (cleared != *view || !self.typed.is_empty())
                && link(ui, &t("messages-reset"), &cleared.href(), follow).clicked()
            {
                self.typed.clear();
            }
            // 探した語は長さが分からないので、折ってよい。
            ui.style_mut().wrap_mode = None;
            if let Some(q) = view.get("q") {
                let label = t_with("messages-q", [("value", q.into())]);
                let without = view.with(&[("q", None)]).href();
                link(ui, &format!("{label} ×"), &without, follow)
                    .on_hover_text(t("messages-tag-remove"));
            }
        });
        ui.add_space(4.0);
    }
}

/// 待ちと答えの数（列に出す順）。
fn replies(counts: &Counts) -> [(Reply, i64); 4] {
    let of = |answered, on, n| (Reply { answered, on }, n);
    [
        of(false, Party::ProductManager, counts.waiting),
        of(true, Party::ProductManager, counts.answered),
        of(false, Party::Review, counts.review_waiting),
        of(false, Party::Tpm, counts.escalated),
    ]
}

/// その返事の状態に絞る引数。
fn reply_changes(reply: Reply) -> [(&'static str, Option<&'static str>); 2] {
    let state = if reply.answered {
        "answered"
    } else {
        "waiting"
    };
    [("reply", Some(state)), ("on", reply.on.param())]
}

fn is_on(view: &View, reply: Reply) -> bool {
    let changes = reply_changes(reply);
    changes.iter().all(|(name, value)| view.get(name) == *value)
}

/// 引数 `name` の候補。今の絞りの値が候補に無ければ（候補は、上流が数を切る）、頭に足す。
fn options<'a>(
    view: &'a View,
    name: &'a str,
    choices: &'a [Choice],
    label: impl Fn(&Choice) -> String,
    rows: &[Page],
) -> Vec<Pick<'a>> {
    let current = view.get(name);
    let missing = current.filter(|value| choices.iter().all(|c| c.value != *value));
    let missing = missing.map(|value| {
        // 送り手の値は id なので、読んだ行から名を引く。
        let sessions = rows
            .iter()
            .filter_map(|row| row.sender.as_ref()?.session.as_ref());
        let named = sessions
            .filter(|_| name == "session")
            .find(|s| s.id == value);
        Pick {
            label: named.map_or_else(|| value.to_owned(), |session| session.name.clone()),
            count: String::new(),
            selected: true,
            changes: vec![(name, Some(value))],
        }
    });
    let listed = choices.iter().map(|c| Pick {
        label: label(c),
        count: count(c.count),
        selected: current == Some(c.value.as_str()),
        changes: vec![(name, Some(c.value.as_str()))],
    });
    missing.into_iter().chain(listed).collect()
}

/// 候補の組 1 つ。押すと今の絞りに重ね、選んである候補をもう 1 度押すと外す。候補の多い組は畳み、開くと、中から探せる。
fn group(
    ui: &mut Ui,
    view: &View,
    unfolded: &mut BTreeMap<&'static str, String>,
    name: &str,
    options: Vec<Pick<'_>>,
    follow: &mut Vec<Follow>,
) {
    if options.is_empty() {
        return;
    }
    let (id, title) = match name {
        "reply" => ("reply", t("pages-reply")),
        "verdict" => ("verdict", t("pages-verdict")),
        "session" => ("session", t("pages-sender")),
        "role" => ("role", t("pages-role")),
        "workspace" => ("workspace", t("pages-workspace")),
        "kind" => ("kind", t("pages-kind")),
        "key" => ("key", t("pages-key")),
        _ => ("project", t("messages-project")),
    };
    heading(ui, title);
    let folds = options.len() > FOLD;
    let open = folds && unfolded.contains_key(id);
    let mut needle = String::new();
    if open && let Some(typed) = unfolded.get_mut(id) {
        let edit = egui::TextEdit::singleline(typed)
            .hint_text(t("pages-find-choice"))
            .desired_width(f32::INFINITY);
        ui.add(edit);
        needle = typed.trim().to_lowercase();
    }
    let mut hidden = 0;
    for (n, option) in options.iter().enumerate() {
        let shown = if folds && !open {
            n < HEAD || option.selected
        } else {
            option.label.to_lowercase().contains(&needle)
        };
        if !shown {
            hidden += 1;
            continue;
        }
        let off: Vec<_> = option
            .changes
            .iter()
            .map(|(name, _)| (*name, None))
            .collect();
        let next = view.with(if option.selected {
            &off
        } else {
            &option.changes
        });
        let (label, count) = (&option.label, &option.count);
        choice(
            ui,
            label,
            label,
            count,
            option.selected,
            &next.href(),
            follow,
        );
    }
    if open {
        if ui.small_button(t("pages-fold")).clicked() {
            unfolded.remove(id);
        }
    } else if hidden > 0 {
        let more = t_with("pages-unfold", [("count", count(hidden).into())]);
        if ui.small_button(more).clicked() {
            unfolded.insert(id, String::new());
        }
    }
}

/// 答え `answer` の行の、見たレビューを覚える。読めていなければ、その訳を返す。
fn reviewed(all: &mut HashMap<String, Vec<Review>>, answer: &Pages) -> Option<Text> {
    match &answer.reviews {
        Section::Ready(reviews) => {
            for page in &answer.pages {
                all.remove(&page.path);
            }
            for review in reviews {
                all.entry(review.target.clone())
                    .or_default()
                    .push(review.clone());
            }
            None
        }
        Section::Failed(why) => Some(why.clone()),
    }
}

/// 読んだページの、その場の絞り。本文は持っていないので、見る所は、題・Key・種類と番号・役割・送り手の名。
fn fits(needle: &str) -> impl Fn(&Page) -> bool + '_ {
    let needle = needle.to_lowercase();
    move |page| {
        let sender = page
            .sender
            .as_ref()
            .and_then(|sender| sender.session.as_ref());
        let name = format!("{}-{}", page.kind, page.n);
        let texts = [&page.title, &page.key, &name, &page.role].into_iter();
        let mut texts = texts.chain(sender.map(|session| &session.name));
        texts.any(|text| text.to_lowercase().contains(&needle))
    }
}

fn sift<'a>(key: &'a str, fits: &'a dyn Fn(&Page) -> bool) -> Sift<'a, Page> {
    Sift { key, fits }
}

/// 行を描く時に、どの行も使う物。
struct Rows<'a> {
    view: &'a View,
    /// 色を付ける字。
    needle: &'a str,
    reviews: &'a HashMap<String, Vec<Review>>,
    unread: &'a Unread,
    follow: &'a mut Vec<Follow>,
}

impl Rows<'_> {
    /// ページ 1 枚。題のほか、行の空いた所を押しても開く。
    fn row(&mut self, ui: &mut Ui, page: &Page) {
        let colors = colors(ui);
        let href = self.view.opening(Some(&page.path)).href();
        let opened = self.view.get("open") == Some(&page.path);
        let row = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
            let hovered = ui.response().hovered();
            let ground = match (opened, hovered) {
                (true, _) => colors.card,
                (false, true) => colors.panel,
                _ => Color32::TRANSPARENT,
            };
            let margin = Margin {
                left: 12,
                right: 8,
                top: 8,
                bottom: 10,
            };
            Frame::new()
                .fill(ground)
                .inner_margin(margin)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // 押せる物の高さでなく、字の高さに詰める。
                    ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    self.head(ui, page);
                    self.title(ui, page, &href);
                    // 足の行: 見た物・レビュー・役割・送り手。1 段に並べ、幅が足りなければ折り返す。
                    ui.horizontal_wrapped(|ui| {
                        self.links(ui, page);
                        self.foot(ui, page);
                    });
                });
        });
        act(&row.response, &href, self.follow);
        let rect = row.response.rect;
        let border = Stroke::new(1.0, colors.line);
        ui.painter().hline(rect.x_range(), rect.bottom(), border);
        if let Some(color) = alarm(colors, page.reply) {
            let stripe = Rect::from_min_max(rect.min, pos2(rect.left() + 3.0, rect.bottom()));
            ui.painter().rect_filled(stripe, 0.0, color);
        }
    }

    /// 頭の行: 時刻・Key（押すと、その Key に絞る）・種類と番号・判定・返事の状態。
    fn head(&mut self, ui: &mut Ui, page: &Page) {
        let colors = colors(ui);
        ui.horizontal_wrapped(|ui| {
            if self.unread.is(&page.path, page.created_at) {
                ui.label(
                    RichText::new(t("pages-unread"))
                        .small()
                        .color(colors.accent),
                );
            }
            let time = RichText::new(clock::local(page.created_at)).small();
            ui.label(time.color(colors.mute)).on_hover_text(t_with(
                "page-moment",
                [("at", clock::iso(page.created_at).into())],
            ));
            let key = [("project", Some(&*page.project)), ("key", Some(&*page.key))];
            let narrowed = self.view.with(&key).href();
            link(ui, &page.key, &narrowed, self.follow).on_hover_text(t("pages-by-key"));
            ui.strong(format!("{}-{}", page.kind, page.n));
            if let Some(verdict) = &page.verdict {
                let ink = verdict_color(colors, verdict);
                ui.label(RichText::new(verdict_name(verdict)).color(ink));
            }
            if let Some(reply) = page.reply {
                let ink = alarm(colors, page.reply).unwrap_or(colors.mute);
                ui.label(RichText::new(reply_name(reply)).color(ink));
            }
        });
    }

    fn title(&mut self, ui: &mut Ui, page: &Page, href: &str) {
        if page.title.is_empty() {
            let untitled = RichText::new(t("pages-untitled")).color(colors(ui).mute);
            link_as(ui, untitled, href, self.follow);
        } else {
            let title = loosely_marked(ui, &page.title, self.needle, colors(ui).fg);
            link_as(ui, title, href, self.follow);
        }
    }

    /// 見た物（レビューのページ）か見る物と、このページを見たレビュー。
    fn links(&mut self, ui: &mut Ui, page: &Page) {
        let colors = colors(ui);
        let small = |text: String| RichText::new(text).small().color(colors.mute);
        if !page.targets.is_empty() {
            let label = if page.kind == "review" {
                t("pages-seen")
            } else {
                t("pages-to-see")
            };
            ui.label(small(label));
            for target in &page.targets {
                self.target(ui, target, page);
            }
        }
        if let Some(reviews) = self.reviews.get(&page.path) {
            ui.label(small(t("pages-reviews")));
            for review in reviews {
                self.target(ui, &review.path, page);
                if let Some(verdict) = &review.verdict {
                    let ink = verdict_color(colors, verdict);
                    ui.label(RichText::new(verdict_name(verdict)).small().color(ink));
                }
            }
        }
    }

    /// 行の中の link。置き場のページは、この画面の中で開く。
    fn target(&mut self, ui: &mut Ui, target: &str, page: &Page) {
        let label = link_label(target, &page.project, &page.key);
        let inside = Address::parse(target).is_some();
        let href = if inside {
            self.view.opening(Some(target)).href()
        } else {
            target.to_owned()
        };
        link(ui, &label, &href, self.follow).on_hover_text(target);
    }

    /// 役割・workspace・送り手（押すと、時系列のそのセッション）。
    fn foot(&mut self, ui: &mut Ui, page: &Page) {
        let mute = colors(ui).mute;
        let small = |text: &str| RichText::new(text).small().color(mute);
        ui.label(small(&page.role));
        if !page.workspace.is_empty() {
            ui.label(small(&page.workspace));
        }
        if let Some(sender) = &page.sender {
            sent_by(ui, sender, self.follow);
        }
    }
}

/// 送り手の名。castlist が知るセッションなら、時系列でそのセッションを選ぶ link。付随する id は、重ねると出る。
pub fn sent_by(ui: &mut Ui, sender: &Sender, follow: &mut Vec<Follow>) {
    match &sender.session {
        Some(session) => {
            let id = [("session".to_owned(), session.id.clone())];
            let href = query::url(&PageScreen::Network.path(), &id);
            let name = RichText::new(&session.name)
                .small()
                .color(colors(ui).accent);
            link_as(ui, name, &href, follow)
        }
        None => note(ui, t("pages-unconfirmed")),
    }
    .on_hover_text(&sender.reference);
}

/// 置き場の縮めの今を 1 行で出す。前の回が落ちた時と、候補が線を越えて 2 日より縮めていない時は、色で目立たせる。
fn shrink_line(ui: &mut Ui, shrink: &Shrink) {
    let at = || {
        let at = shrink.last_shrunk_at.map(clock::local);
        at.unwrap_or_else(|| t("pages-shrink-never")).into()
    };
    let pending = || count(shrink.pending_count).into();
    let pending_bytes = || bytes(shrink.pending_bytes).into();
    let threshold = || bytes(shrink.threshold_bytes).into();
    let ink = colors(ui);
    let (line, ink) = match shrink.state {
        ShrinkState::Off => {
            let line = t_with(
                "pages-shrink-off",
                [
                    ("at", at()),
                    ("pending", pending()),
                    ("pendingBytes", pending_bytes()),
                ],
            );
            (line, ink.mute)
        }
        ShrinkState::Failed => {
            let run = shrink.last_run.as_ref();
            let failed = count(run.map_or(0, |run| run.failed));
            let stopped = run.and_then(|run| run.stopped.clone());
            let stopped = stopped.unwrap_or_else(|| t("pages-shrink-not-stopped"));
            let line = t_with(
                "pages-shrink-failed",
                [
                    ("at", at()),
                    ("failed", failed.into()),
                    ("stopped", stopped.into()),
                ],
            );
            (line, ink.bad)
        }
        ShrinkState::Behind => {
            let line = t_with(
                "pages-shrink-behind",
                [
                    ("at", at()),
                    ("pending", pending()),
                    ("pendingBytes", pending_bytes()),
                    ("threshold", threshold()),
                ],
            );
            (line, ink.warn)
        }
        ShrinkState::Fine => {
            let line = t_with(
                "pages-shrink",
                [
                    ("at", at()),
                    ("shrunk", count(shrink.shrunk_count).into()),
                    ("saved", bytes(shrink.saved_bytes).into()),
                    ("pending", pending()),
                    ("pendingBytes", pending_bytes()),
                    ("threshold", threshold()),
                ],
            );
            (line, ink.mute)
        }
    };
    ui.add(egui::Label::new(RichText::new(line).small().color(ink)).wrap());
}
