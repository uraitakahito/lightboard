//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザには触れない。頼みたいことは [`Effect`] で出し、外（ブラウザの入口 `web.rs` か、試験）が行う。
use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{CentralPanel, ColorImage, Frame, Panel, RichText, ScrollArea, TextWrapMode, Ui};
use lightboard_core::clock;
use lightboard_core::home::{Home, Service, Status};
use lightboard_core::links::Links;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen;
use lightboard_core::skins::{self, Entry, Listing, Sign, name_ok};

use crate::board;
use crate::board::prop::Source;
use crate::i18n::{self, Lang, t, t_with, text};
use crate::link::{self, Follow, link, tab};
use crate::mark;
use crate::messages;
use crate::model::Pixels;
use crate::network::{self, stage::Pick};
use crate::pages;
use crate::parts::{gear, heading, note, remote};
use crate::remote::{Failure, Fetch, Remote};
use crate::settings::saved::{self, Group};
use crate::settings::screen::{Choice, Forget};
use crate::settings::{self, Settings, Tone};
use crate::skin;
use crate::sound::{self, Sound};
use crate::task;
use crate::tasks;
use crate::theme::colors;
use crate::unread;
use lightboard_core::screen::Topic;

/// 画面の外に頼むこと。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// server から読む。答えは [`App::answered`] に渡す。
    Fetch(Fetch),
    /// 今の URL をこの path に替え、履歴に 1 つ積む。
    Push(String),
    /// 新しいタブで開く（`http://`・`https://` の URL か、`/` で始まる path だけ）。
    Open(String),
    /// この URL を写す（path なら、頭に今の origin を足す）。
    CopyUrl(String),
    /// tab の題を替える。
    Title(String),
    /// 選んだ言語を覚える。
    Lang(Lang),
    /// 選んだ見せ方（名と値）を覚える。次に開いた時に [`App::restore`] に渡す。
    Save(&'static str, String),
    /// 覚えた物を、覚える所から消す（ほかの tab には、消した知らせが届き、[`App::forget`] に渡す）。
    Forget(&'static str),
    /// 手元の file を選ぶ窓を開く。値は、出す拡張子（`.png,.txt`）。選んだ物は [`App::chosen`] に渡す。
    Choose(String),
    /// 現況で、返事待ちが新しく増えた（値は、その待ちの名と、鳴らし方）。ほかの tab がもう鳴らした待ち（[`sound::fresh`]）で
    /// なければ、鳴らす（回数は設定に従う）。
    Ring(Vec<String>, Tone),
    /// 試しに鳴らす（値は鳴らし方。回数も設定に従う。ほかの tab の控えは見ない）。
    Chime(Tone),
    /// この URL の図を読んで、見本の大きさに縮める。[`App::pictured`] に渡す。
    Picture(String),
    /// 看板のモデルの絵を解く。[`App::decoded`] に渡す。
    Decode(board::prop::Decode),
    /// file を送る。答えは [`App::answered`] に渡す。
    Upload {
        id: u64,
        url: String,
        media: String,
        body: Arc<Vec<u8>>,
    },
}

/// 本文の枠に出すページ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageView {
    pub url: String,
    /// 枠の名（読み上げに使う）。
    pub title: String,
}

/// 新着の知らせ（`GET /api/events`）の流れで起きた事。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// つながった（切れていた間の知らせは来ないので、読み直す）。
    Opened,
    /// 切れた。
    Closed,
    /// 知らせ。値は、その名（[`EVENTS`]）と中身。
    Event(String, String),
}

/// message-records が、メッセージの記録を書いた・替えた時の知らせの名。
const RECORDED: &str = "message-record";
/// 聞く知らせの名。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const EVENTS: [&str; 5] = [
    RECORDED,
    pages::PLACED,
    pages::MARKED[0],
    pages::MARKED[1],
    pages::FILED,
];

/// 画面（ブラウザに配る wasm）に入る、第三者の crate の許しの文。server が返す。
const LICENSES: &str = "/static/licenses.txt";

/// 覚える見せ方の名。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const SAVED: [&str; 8] = [
    board::cards::FOLDED,
    messages::DENSITY,
    tasks::HIDDEN,
    unread::SINCE,
    unread::SEEN,
    sound::SOUND,
    settings::SETTINGS,
    settings::SKIN,
];

/// 隠れたタブで、題の数と音のために読み直す間（ミリ秒）。
pub const AWAY: i64 = 60_000;

/// 画面の全部。
pub struct App {
    lang: Lang,
    /// 今の URL の path と引数。
    path: String,
    query: Pairs,
    /// 今の画面（知らない path なら `None`）。
    screen: Option<Screen>,
    home: Remote<Home>,
    links: Remote<Links>,
    /// 現況の図の看板のモデル（server の設定で置いたモデル。1 度だけ読み、読み直さない）。
    model: board::prop::Loader,
    /// server に在るスキンの一覧（使う人が置いた folder。見た目を使う画面で 1 度だけ読む）。
    skins: Remote<Listing>,
    /// 選んだスキン（folder の名。標準なら無い。ブラウザが覚える）。
    skin: Option<String>,
    /// 今の見た目（選んだスキンの欄を読んだ物。標準・一覧に無いスキンなら既定）。
    look: skin::Read,
    messages: messages::Screen,
    board: board::Screen,
    network: network::Screen,
    pages: pages::Screen,
    tasks: tasks::Screen,
    task: task::Screen,
    effects: Vec<Effect>,
    /// 次の読みの頼みの番号。
    next_id: u64,
    /// 新着の知らせを受けて、まだ読み直していない。
    stale: bool,
    /// 新着で読み直した時刻（egui の秒）。
    renewed: Option<f64>,
    /// 新着の知らせの流れが切れている。
    cut: bool,
    /// 動きを減らす。
    calm: bool,
    /// 上の帯の高さ。
    bar: f32,
    /// タブが隠れた時刻と、その後に読み直した時刻（UNIX のミリ秒）。
    away: Option<(i64, i64)>,
    /// 設定（ブラウザが覚える）。
    settings: Settings,
    /// OS の「動きを減らす」。
    calm_system: bool,
    /// ブラウザが、今、音を鳴らさせる。
    audible: bool,
    /// 設定の画面の「元の画面へ」の行き先（設定の画面を開く前の画面。無ければ現況）。
    back: Option<String>,
    /// 設定の「みな消す」の確かめの段にいる。
    asking: bool,
}

impl App {
    /// 言語 `lang` で、URL の `path`・`search`（`?…`）の画面を開く。
    pub fn new(lang: Lang, path: &str, search: &str) -> Self {
        let mut app = Self {
            lang,
            path: String::new(),
            query: Pairs::new(),
            screen: None,
            home: Remote::default(),
            links: Remote::default(),
            model: board::prop::Loader::default(),
            skins: Remote::default(),
            skin: None,
            look: skin::Read::default(),
            messages: messages::Screen::default(),
            board: board::Screen::default(),
            network: network::Screen::default(),
            pages: pages::Screen::default(),
            tasks: tasks::Screen::default(),
            task: task::Screen::default(),
            effects: Vec::new(),
            next_id: 0,
            stale: false,
            renewed: None,
            cut: false,
            calm: false,
            bar: 0.0,
            away: None,
            settings: Settings::default(),
            calm_system: false,
            audible: false,
            back: None,
            asking: false,
        };
        app.moved(path, search);
        app
    }

    /// 覚えた物が消えた（この tab か、ほかの tab で）。tab ごとに持つ見せ方でも、手元の値を既定にする（読み直しでなく、
    /// 既定に戻す。そうしないと、次に覚え直す時に古い値を書き戻す）。
    pub fn forget(&mut self, name: &str) {
        match name {
            messages::DENSITY => self.messages.forget(),
            unread::SINCE | unread::SEEN => self.pages.unread.forget(),
            tasks::HIDDEN => self.tasks.restore(""),
            board::cards::FOLDED => self.board.restore(""),
            sound::SOUND | settings::SETTINGS => {
                self.settings.restore(name, "");
                self.calm = self.settings.calm(self.calm_system);
            }
            settings::SKIN => self.wear(None),
            // 言語の写し（`lightboard-lang`）を消しても、言語は cookie のまま替えない。
            _ => {}
        }
    }

    /// まとまり 1 つを、この tab で既定にし、覚える所から消す。
    fn forget_group(&mut self, group: Group) {
        for name in group.names() {
            self.forget(name);
            self.effects.push(Effect::Forget(name));
        }
    }

    /// 設定の「覚えている物」に並べる行。
    fn saved_lines(&self) -> Vec<saved::Line> {
        let none = || t("saved-none");
        Group::ALL
            .into_iter()
            .map(|group| {
                let (content, kept) = match group {
                    Group::Hidden => {
                        let hidden = self.tasks.hidden();
                        let names: Vec<&str> = hidden.iter().map(String::as_str).collect();
                        (
                            if names.is_empty() {
                                none()
                            } else {
                                names.join(&t("saved-join"))
                            },
                            !names.is_empty(),
                        )
                    }
                    Group::Unread => match self.pages.unread.kept() {
                        (Some(since), seen) => (
                            t_with(
                                "saved-unread-content",
                                [("since", clock::local(since).into()), ("seen", seen.into())],
                            ),
                            true,
                        ),
                        (None, _) => (none(), false),
                    },
                    Group::Density => {
                        let dense = self.messages.dense();
                        let name = if dense {
                            t("saved-density-dense")
                        } else {
                            t("saved-density-wide")
                        };
                        (name, dense)
                    }
                    Group::Folded => {
                        let cards = self.board.folded_cards();
                        let names: Vec<String> = cards.iter().map(|card| card.title()).collect();
                        (
                            if names.is_empty() {
                                none()
                            } else {
                                names.join(&t("saved-join"))
                            },
                            !names.is_empty(),
                        )
                    }
                    Group::Settings => {
                        let changed = self.settings != Settings::default() || self.skin.is_some();
                        (
                            if changed {
                                t("saved-settings-changed")
                            } else {
                                t("saved-settings-default")
                            },
                            changed,
                        )
                    }
                };
                saved::Line {
                    group,
                    content,
                    kept,
                }
            })
            .collect()
    }

    /// 覚えた見せ方を戻す。知らない名と値は、何もしない。
    pub fn restore(&mut self, name: &str, value: &str) {
        match name {
            messages::DENSITY => self.messages.restore(value),
            unread::SINCE | unread::SEEN => self.pages.unread.restore(name, value),
            tasks::HIDDEN => self.tasks.restore(value),
            sound::SOUND | settings::SETTINGS => {
                let shown = self.settings.plinth.shown();
                self.settings.restore(name, value);
                self.calm = self.settings.calm(self.calm_system);
                self.plinth_moved(shown);
            }
            settings::LANG => {
                // ほかの tab で選んだ言語。
                if let Some(lang) = settings::lang_of(value).filter(|lang| *lang != self.lang) {
                    self.lang = lang;
                    self.title();
                    self.reload();
                }
            }
            board::cards::FOLDED => self.board.restore(value),
            // 覚えたスキン（ほかの tab で選んだ時も）。図の割り当ては、選んだ時に設定へ写してあるので、ここでは替えない。
            settings::SKIN => self.wear(name_ok(value).then(|| value.to_owned())),
            _ => {}
        }
    }

    /// 選んだスキンの、一覧の行（一覧がまだ無い・一覧に無い・読めないスキンなら無い）。
    fn worn(&self) -> Option<&Entry> {
        let id = self.skin.as_deref()?;
        let skins = &self.skins.data()?.skins;
        skins
            .iter()
            .find(|skin| skin.id == id && skin.body.is_some())
    }

    /// 設定の画面に並べるスキン。名は、今の言語の字（無ければ書いてある初めの字、それも無ければ folder の名）。
    fn choices(&self) -> Vec<Choice> {
        let worn = self.worn().map(|worn| worn.id.as_str());
        let skins = self.skins.data().map(|listing| listing.skins.as_slice());
        let choice = |entry: &Entry| {
            let names = entry.body.as_ref().map(|body| &body.name);
            let name = names.and_then(|names| names.get(self.lang.id()).or(names.values().next()));
            Choice {
                name: name.map_or_else(|| entry.id.clone(), |name| name.chars().take(40).collect()),
                chosen: worn == Some(entry.id.as_str()),
                unread: entry.unread.map(skin::unread_text),
            }
        };
        skins.unwrap_or_default().iter().map(choice).collect()
    }

    /// スキンを替える（標準は `None`）。覚えるのは [`Self::choose`]。
    fn wear(&mut self, skin: Option<String>) {
        self.skin = skin;
        // そのスキンが看板のモデルをどうするかが分かるまで、モデルは読まない（出す前の頼みは取り下げる）。
        if !self.settled()
            && let Some(id) = self.model.hold()
        {
            self.effects
                .retain(|effect| !matches!(effect, Effect::Fetch(fetch) if fetch.id == id));
        }
        self.dress();
    }

    /// 看板のモデルの読む先が決まっている（スキンを覚えていないか、一覧が届いたか、一覧を読めないと分かった）。
    fn settled(&self) -> bool {
        self.skin.is_none() || self.skins.data().is_some() || self.skins.failed().is_some()
    }

    /// 選んだスキンを効かせる（選びが替わった時と、一覧が届いた時）: 役割の色と形と、看板のモデルの読む先。
    fn dress(&mut self) {
        let worn = self.worn();
        let source = match worn.map(|worn| (worn.sign, &worn.id)) {
            Some((Sign::Own, id)) => Source::Skin(id.clone()),
            Some((Sign::None, _)) => Source::Off,
            Some((Sign::Default, _)) | None => Source::Server,
        };
        let body = worn.and_then(|worn| worn.body.as_ref());
        let look = body.map(skin::read).unwrap_or_default();
        // 時系列の図は、作った時の色と形を覚えているので、作り直す。
        if look.skin != self.look.skin {
            self.network.restyle();
        }
        self.look = look;
        self.model.aim(source);
        self.fetch_model();
    }

    /// 設定の画面でスキンを選んだ: 覚えて効かせ、スキンが図の割り当てを持てば、設定の割り当てをその値にする。
    fn choose(&mut self, skin: Option<String>) {
        if skin == self.skin {
            return;
        }
        self.effects.push(match &skin {
            Some(id) => Effect::Save(settings::SKIN, id.clone()),
            None => Effect::Forget(settings::SKIN),
        });
        self.wear(skin);
        if let Some(rules) = self.look.rules {
            let mut settings = self.settings;
            settings.rules = rules;
            self.set_settings(settings);
        }
    }

    /// 看板のモデルを、読む先ごとに 1 度だけ読む（無い・読めない時も、頼み直さない）。スキンを覚えている間は、その
    /// スキンが看板のモデルをどうするかが分かるまで（一覧が届くか、読めないと分かるまで）待つ。
    fn fetch_model(&mut self) {
        if self.screen == Some(Screen::Board) && self.settled() && self.model.due() {
            let fetch = self.model.fetch(self.next_id);
            self.next_id += 1;
            self.effects.push(Effect::Fetch(fetch));
        }
    }

    /// ブラウザが、今、音を鳴らさせるかを伝える（開き直した後は、画面を 1 度押すまで鳴らさせない）。
    pub fn audible(&mut self, audible: bool) {
        self.audible = audible;
    }

    /// 音の様子。
    pub fn sound(&self) -> Sound {
        match (self.settings.sound, self.audible) {
            (false, _) => Sound::Off,
            (true, true) => Sound::On,
            (true, false) => Sound::Locked,
        }
    }

    /// 押すと音を鳴らせるようにする画面か（現況。鳴らせるようにするのは web の側で、押した時の扱いの中でする）。
    pub fn wants_sound(&self) -> bool {
        matches!(
            self.screen,
            Some(Screen::Board | Screen::Settings(Topic::Sound))
        )
    }

    /// 設定の画面の「元の画面へ」の行き先。
    fn back_href(&self) -> String {
        self.back.clone().unwrap_or_else(|| Screen::Board.path())
    }

    /// 新着の知らせを聞く画面か（聞くのは、今の画面が使う時だけ。つなぎは、ブラウザの同じ相手への枠を 1 本使い続ける）。
    pub fn listening(&self) -> bool {
        match self.screen {
            Some(Screen::Network) => self.network.listening(),
            Some(
                Screen::Board | Screen::Pages | Screen::Messages | Screen::Tasks | Screen::Task(_),
            ) => true,
            _ => false,
        }
    }

    /// OS の「動きを減らす」を伝える（設定が「OS に従う」の時だけ使う）。
    pub fn calm(&mut self, calm: bool) {
        self.calm_system = calm;
        self.calm = self.settings.calm(calm);
    }

    /// 今の設定。
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// 設定を替えた。覚えて、効かせる（明暗は、次に描く時に効く）。
    fn set_settings(&mut self, settings: Settings) {
        if settings == self.settings {
            return;
        }
        let shown = self.settings.plinth.shown();
        self.settings = settings;
        self.calm = self.settings.calm(self.calm_system);
        self.save_settings();
        self.plinth_moved(shown);
    }

    /// 台座の「並べる repo」の長さが `before` から替わったら、現況を今の長さで読み直す（読む長さが替わるので）。
    fn plinth_moved(&mut self, before: i64) {
        if self.settings.plinth.shown() != before && self.screen == Some(Screen::Board) {
            self.reload();
        }
    }

    fn save_settings(&mut self) {
        let saves = self.settings.saves().into_iter();
        self.effects
            .extend(saves.map(|(name, value)| Effect::Save(name, value)));
    }

    /// 3D の図を出す画面か（出さない間は、図の絵を手放してよい）。
    pub fn drawing(&self) -> bool {
        matches!(self.screen, Some(Screen::Board | Screen::Network))
    }

    /// 新着で読み直す間（秒）。知らせは、1 秒に何件も来る事が在る。課題の一覧は、期間の記録をみな読むので、長く空ける。
    fn pause(&self) -> f64 {
        match self.screen {
            Some(Screen::Board) => board::PAUSES[0],
            Some(Screen::Network) => self.network.pauses()[0],
            Some(Screen::Tasks) => 3.0,
            _ => 1.0,
        }
    }

    /// 新着で読み直す物を、今、読んでいるか。
    fn loading(&self) -> bool {
        match self.screen {
            Some(Screen::Messages) => self.messages.loading(),
            Some(Screen::Board) => self.board.board.state() == "loading",
            Some(Screen::Network) => self.network.graph.state() == "loading",
            Some(Screen::Pages) => self.pages.loading(),
            Some(Screen::Tasks) => self.tasks.tasks.state() == "loading",
            Some(Screen::Task(_)) => self.task.thread.state() == "loading",
            _ => false,
        }
    }

    /// 新着の知らせを受ける。
    pub fn noticed(&mut self, notice: Notice) {
        match notice {
            Notice::Opened => (self.cut, self.stale) = (false, true),
            Notice::Closed => self.cut = true,
            Notice::Event(name, data) => {
                let marked = pages::MARKED.contains(&name.as_str());
                if name == RECORDED {
                    self.messages.heard(&data);
                } else if marked {
                    self.pages.heard(&data);
                }
                // 流れは 1 本なので、今の画面が使わない知らせも来る。
                self.stale |= match self.screen {
                    Some(Screen::Board) => true,
                    Some(Screen::Pages) => {
                        let filed = name == pages::FILED && self.pages.filed(&data);
                        marked || filed || name == pages::PLACED
                    }
                    _ => name == RECORDED,
                };
            }
        }
    }

    /// 今の画面が、本文の枠に出すページ（置き場の URL を、まだ読めていなければ無い）。
    pub fn page_view(&self) -> Option<PageView> {
        let path = match self.screen {
            Some(Screen::Pages) => self.pages.open()?,
            _ => return None,
        };
        i18n::set(self.lang);
        Some(PageView {
            url: format!("{}{path}", self.links.data()?.artifact_shelf),
            title: t("pages-body"),
        })
    }

    /// 隠れたタブでも、時々読み直す画面か（題に数を出す画面と、音を鳴らせる現況）。
    pub fn counted(&self) -> bool {
        match self.screen {
            Some(Screen::Messages | Screen::Pages) => true,
            Some(Screen::Board) => self.sound() == Sound::On,
            _ => false,
        }
    }

    /// タブが隠れているか（`away`）を伝える。隠れている間は知らせを聞かないので、題の数と音のために [`AWAY`] ごとに読み直す。
    pub fn away(&mut self, away: bool, now: i64) {
        match self.away {
            Some(_) if !away => {
                self.away = None;
                self.title();
            }
            Some((since, read)) if self.counted() && now - read >= AWAY => {
                self.away = Some((since, now));
                self.reload();
            }
            None if away => self.away = Some((now, now)),
            _ => {}
        }
    }

    /// 頼みたいことを取り出す。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// 読みの答えを受ける。
    pub fn answered(&mut self, id: u64, answer: Result<Vec<u8>, Failure>) {
        self.home.answered(id, &answer);
        self.links.answered(id, &answer);
        // スキンの一覧が届いた（読めないと分かった）ら、覚えたスキンを効かせる。
        let skins = self.skins.state();
        self.skins.answered(id, &answer);
        if self.skins.state() != skins {
            self.dress();
        }
        let wanted = self.model.answered(id, &answer);
        self.effects.extend(wanted.into_iter().map(Effect::Decode));
        if let Some(fetch) = self.model.surround(self.next_id) {
            self.next_id += 1;
            self.effects.push(Effect::Fetch(fetch));
        }
        self.tasks.tasks.answered(id, &answer);
        self.task.answered(id, &answer);
        let rung = self.board.answered(id, &answer);
        let rung = self.settings.rings(rung);
        if !rung.is_empty() && self.screen == Some(Screen::Board) && self.sound() == Sound::On {
            self.effects.push(Effect::Ring(rung, self.settings.tone()));
        }
        self.network.answered(id, &answer);
        if self.messages.answered(id, &answer) && self.screen == Some(Screen::Messages) {
            // 題に、まだ届いていない数を出す。
            self.title();
        }
        if self.pages.answered(id, &answer) && self.screen == Some(Screen::Pages) {
            // 題に、返事待ちの数を出す。
            self.title();
        }
        self.stale |= self.pages.shelf.answered(id, &answer);
    }

    /// 手元の file（名と、バイトの大きさ）を選んだ（落とした）。番号が返ったら、中身を読んで [`Self::taken`] に渡す。
    /// `left` は、一緒に落とした、受けない file の数。
    pub fn chosen(&mut self, name: &str, size: i64, left: usize) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let on = self.screen == Some(Screen::Pages);
        (on && self.pages.chosen(id, (name, size), left)).then_some(id)
    }

    /// 選んだ file の中身（読めなければ無い）と、図ならその見本を受ける。
    pub fn taken(&mut self, id: u64, body: Option<Vec<u8>>, picture: Option<ColorImage>) {
        self.pages.shelf.taken(id, body, picture);
    }

    /// 図の見本を受ける（読めなければ無い）。
    pub fn pictured(&mut self, url: &str, picture: Option<ColorImage>) {
        self.pages.shelf.pictured(url, picture);
    }

    /// 看板のモデルの、解いた絵を受ける（解けなければ無い）。
    pub fn decoded(&mut self, model: u64, index: usize, pixels: Option<Pixels>) {
        self.model.decoded(model, index, pixels);
    }

    /// URL が替わった（開いた・移った・ブラウザの戻ると進む）。
    pub fn moved(&mut self, path: &str, search: &str) {
        let previous = query::url(&self.path, &self.query);
        let was_settings = matches!(self.screen, Some(Screen::Settings(_)));
        path.clone_into(&mut self.path);
        self.query = query::parse(search);
        let before = std::mem::replace(&mut self.screen, Screen::parse(path));
        let here = before == self.screen;
        // 設定の画面の「元の画面へ」は、開く前の画面（直に開いた時は、無い）。
        if matches!(self.screen, Some(Screen::Settings(_))) && !was_settings {
            self.back = before.is_some().then_some(previous);
        }
        match &self.screen {
            Some(Screen::Board) => self.board.moved(),
            Some(Screen::Messages) => self.messages.moved(&self.query),
            Some(Screen::Network) => self.network.moved(&self.query, here),
            Some(Screen::Pages) => self.pages.moved(&self.query),
            Some(Screen::Tasks) => self.tasks.moved(&self.query),
            Some(Screen::Task(key)) => self.task.moved(key, &self.query),
            _ => {}
        }
        // 聞かない画面に移れば、つなぎは閉じる。次は、つながった所から始まる。
        self.cut &= self.listening();
        // 移った先の物は、すぐ読む。時系列の、選んだ物だけが替わった時は図を読まないので、読み直しの待ちを残す。
        self.stale &= self.screen == Some(Screen::Network) && self.network.same();
        self.title();
        self.reload();
    }

    /// 今の画面を読み直す（外の画面の URL も、まだ読めていなければ読む）。
    pub fn reload(&mut self) {
        if self.links.data().is_none() {
            self.fetch("/api/links", |app| &mut app.links);
        }
        // スキンの一覧は、見た目を使う画面（現況・時系列・設定）で 1 度だけ読む（一覧は server が起きた時に決まる）。
        // 読めなかった時は、設定の「見た目」を開いた時に読み直す。
        let wanted = match self.screen {
            Some(Screen::Board | Screen::Network | Screen::Settings(_)) => {
                let look = self.screen == Some(Screen::Settings(Topic::Look));
                self.skins.state().is_empty() || (look && self.skins.failed().is_some())
            }
            _ => false,
        };
        if wanted {
            self.fetch(skins::PATH, |app| &mut app.skins);
        }
        self.fetch_model();
        match self.screen {
            Some(Screen::Home | Screen::Settings(Topic::About)) => {
                self.fetch("/api/home", |app| &mut app.home);
            }
            Some(Screen::Board) => {
                // GitHub の台座の「並べる repo」の長さだけ、CI と merge を読む。
                let url = format!("/api/board?hours={}", self.settings.plinth.shown());
                self.fetch(&url, |app| &mut app.board.board);
            }
            Some(Screen::Messages) => {
                let url = self.messages.url();
                self.fetch(&url, |app| &mut app.messages.feed.first);
            }
            Some(Screen::Network) => {
                if self.network.due() {
                    let url = self.network.url();
                    self.fetch(&url, |app| &mut app.network.graph);
                }
                match (self.network.panel_url(), self.network.pick()) {
                    (Some(url), Some(Pick::Session(_))) => {
                        self.fetch(&url, |app| &mut app.network.panel.session);
                    }
                    (Some(url), Some(Pick::Task(_))) => {
                        self.fetch(&url, |app| &mut app.network.panel.task);
                    }
                    _ => {}
                }
            }
            Some(Screen::Pages) => {
                let url = self.pages.url();
                self.fetch(&url, |app| &mut app.pages.feed.first);
            }
            Some(Screen::Tasks) => {
                let url = self.tasks.url();
                self.fetch(&url, |app| &mut app.tasks.tasks);
            }
            Some(Screen::Task(_)) => {
                let url = self.task.url();
                self.fetch(&url, |app| &mut app.task.thread);
            }
            _ => {}
        }
    }

    fn fetch<T: serde::de::DeserializeOwned>(
        &mut self,
        url: &str,
        which: impl Fn(&mut Self) -> &mut Remote<T>,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        let fetch = which(self).fetch(id, url);
        self.effects.push(Effect::Fetch(fetch));
    }

    fn title(&mut self) {
        i18n::set(self.lang);
        let name = match &self.screen {
            Some(Screen::Task(key)) => key.clone(),
            Some(Screen::Messages) => self.messages.title(),
            Some(Screen::Pages) => self.pages.title(self.away.map(|(since, _)| since)),
            Some(screen) => name(screen),
            None => return,
        };
        let title = t_with("title", [("screen", name.into())]);
        self.effects.push(Effect::Title(title));
    }

    /// 画面の様子（ブラウザの試験が、`<body>` の `data-` の欄で読む）。
    pub fn status(&self) -> BTreeMap<&'static str, String> {
        let screen = self.screen.as_ref().map(Screen::path).unwrap_or_default();
        BTreeMap::from([
            ("screen", screen),
            ("lang", self.lang.id().to_owned()),
            ("home", self.home.state().to_owned()),
            ("messages", self.messages.feed.first.state().to_owned()),
            ("board", self.board.board.state().to_owned()),
            ("flown", self.board.flown().to_string()),
            ("route", self.board.picked_route()),
            ("member", self.board.member()),
            ("model", self.model.state().to_owned()),
            // 効いているスキン（標準と、一覧に無いスキンは空）。
            (
                "skin",
                self.worn().map(|skin| skin.id.clone()).unwrap_or_default(),
            ),
            ("folded", self.board.folded()),
            ("network", self.network.graph.state().to_owned()),
            (
                "panel",
                self.network.panel.state(self.network.pick()).to_owned(),
            ),
            ("pages", self.pages.feed.first.state().to_owned()),
            ("upload", self.pages.shelf.state().to_owned()),
            ("tasks", self.tasks.tasks.state().to_owned()),
            ("task", self.task.thread.state().to_owned()),
            ("sound", format!("{:?}", self.sound()).to_lowercase()),
            // 設定の画面は読む物が無い（「この画面について」は home で読む）ので、開いていれば描ける。
            (
                "settings",
                if matches!(self.screen, Some(Screen::Settings(_))) {
                    "ready"
                } else {
                    ""
                }
                .to_owned(),
            ),
        ])
    }

    /// 現況の図の、道 `id` の跡の画面の点（試験が、跡を押して道を選ぶのに使う）。
    pub fn trail_point(&self, id: &str) -> Option<egui::Pos2> {
        self.board.trail_point(id)
    }

    /// メンバー `id` の、現況の図の立体の画面の点（試験が立体を押すのに使う）。
    pub fn member_point(&self, id: &str) -> Option<egui::Pos2> {
        self.board.member_point(id)
    }

    /// 描く。`now` は今の時刻（UNIX のミリ秒）。
    pub fn ui(&mut self, ui: &mut Ui, now: i64) {
        i18n::set(self.lang);
        skin::set(self.look.skin);
        let theme = self.settings.theme();
        if ui.ctx().options(|options| options.theme_preference) != theme {
            ui.ctx().set_theme(theme);
        }
        let mut follow = Vec::new();
        let mut chosen = self.lang;
        let mut geared = false;
        let bar = Panel::top("bar").show(ui, |ui| {
            let row = ui.horizontal_wrapped(|ui| {
                self.bar(ui, &mut follow);
                let count = self
                    .member_count()
                    .map(|count| t_with("nav-members", [("count", (count as i64).into())]));
                // 右の塊（メンバーの数と歯車）が行の残りの幅に入らなければ、次の行へ折る（数が左の link に重ならない
                // ように。歯車だけなら、今までどおり残りに置く）。
                if let Some(text) = &count {
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    let galley =
                        ui.painter()
                            .layout_no_wrap(text.clone(), font, egui::Color32::PLACEHOLDER);
                    let need = galley.size().x + GEAR_WIDTH + 2.0 * ui.spacing().item_spacing.x;
                    if ui.available_size_before_wrap().x < need {
                        ui.end_row();
                    }
                }
                // 右の端に歯車。
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = matches!(self.screen, Some(Screen::Settings(_)));
                    geared = gear(ui, on, &t("nav-settings"))
                        .on_hover_text(t("nav-settings"))
                        .clicked();
                    // 歯車の左に、今居るメンバーの数（AI-134）。
                    if let Some(text) = count {
                        ui.label(text).on_hover_text(t("nav-members-about"));
                    }
                });
            });
            row.response.rect.height()
        });
        let in_settings = matches!(self.screen, Some(Screen::Settings(_)));
        let escaped = in_settings && ui.input(|input| input.key_pressed(egui::Key::Escape));
        if geared || escaped {
            // 設定の画面の間は、開く前の画面へ戻る。
            let to = if in_settings {
                self.back_href()
            } else {
                Screen::Settings(Topic::Sound).path()
            };
            follow.push(Follow::Go(to));
        }
        // 帯の枠は、前に描いた時の高さで切られる。段の数が替わったら、その場で描き直す。
        if (bar.inner - self.bar).abs() > 0.5 {
            self.bar = bar.inner;
            ui.ctx().request_discard("上の帯の高さが替わった");
        }
        let mut reload = false;
        match self.screen {
            Some(Screen::Network) => {
                self.network.filters(ui, now, &mut follow);
                let usage_view = self
                    .links
                    .data()
                    .and_then(|l| l.token_usage_view.as_deref());
                reload = self.network.beside(ui, usage_view, &mut follow);
                self.renew(ui, self.network.pauses()[1]);
            }
            Some(Screen::Board) => self.renew(ui, board::PAUSES[1]),
            Some(Screen::Settings(topic)) => settings::screen::topics(ui, topic, &mut follow),
            Some(Screen::Messages) => self.messages.filters(ui, &mut follow),
            Some(Screen::Pages) => {
                let saves = self.pages.remember(now).into_iter();
                let saves = saves.map(|(name, value)| Effect::Save(name, value));
                self.effects.extend(saves);
                self.pages.filters(ui, &mut follow);
                self.pages.beside(ui, self.links.data(), &mut follow);
            }
            Some(Screen::Tasks) => {
                let hidden = self.tasks.filters(ui, &mut follow);
                let save = hidden.map(|names| Effect::Save(tasks::HIDDEN, names));
                self.effects.extend(save);
            }
            _ => {}
        }
        // 読んでいる間に来た知らせは、読み終えてから、まとめて 1 度読み直す。
        if self.stale && self.listening() && !self.loading() {
            let time = ui.input(|input| input.time);
            let wait = self.renewed.map_or(0.0, |last| last + self.pause() - time);
            if wait > 0.0 {
                ui.ctx().request_repaint_after_secs(wait as f32);
            } else {
                self.renewed = Some(time);
                self.stale = false;
                self.reload();
            }
        }
        let mut more = None;
        let mut more_pages = None;
        let mut changed = None;
        let (sound_now, back) = (self.sound(), self.back_href());
        let saved = self.saved_lines();
        let choices = self.choices();
        // 下に透かしの余白を取る（巻き物の終わりの行が、透かしの下に入らないように）。
        let central = mark::roomy(Frame::central_panel(ui.style()));
        CentralPanel::default()
            .frame(central)
            .show(ui, |ui| match &self.screen {
                Some(Screen::Settings(topic)) => {
                    let now = settings::screen::Now {
                        settings: &self.settings,
                        lang: self.lang,
                        sound: sound_now,
                        saved: &saved,
                        asking: self.asking,
                        skins: &choices,
                        ignored: &self.look.ignored,
                    };
                    let about = |ui: &mut Ui, follow: &mut Vec<Follow>| {
                        reload = remote(ui, &self.home, |ui, home| {
                            about_screen(ui, home, self.links.data(), follow);
                        });
                    };
                    let body = settings::screen::body(ui, *topic, &now, &back, &mut follow, about);
                    changed = Some(body);
                }
                Some(Screen::Home) => {
                    reload = remote(ui, &self.home, |ui, home| {
                        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            for (screen, about) in SCREENS.iter().zip(about()).skip(1) {
                                ui.horizontal_wrapped(|ui| {
                                    let (name, path) =
                                        (format!("{} →", name(screen)), screen.path());
                                    link::link(ui, &name, &path, &mut follow);
                                    note(ui, about);
                                });
                            }
                            heading(ui, t("home-services"));
                            home.services.iter().for_each(|s| service(ui, s));
                            link::link(ui, &t("home-licenses"), LICENSES, &mut follow);
                        });
                    });
                }
                Some(Screen::Network) => {
                    reload |= self.network.show(ui, self.cut, self.calm, &mut follow);
                }
                Some(Screen::Board) => {
                    let around = board::Around {
                        now,
                        cut: self.cut,
                        calm: self.calm,
                        crown: self.settings.crown,
                        motes: self.settings.motes,
                        plinth: self.settings.plinth,
                        rules: self.settings.rules,
                        links: self.links.data(),
                        prop: self.model.stand(),
                    };
                    reload = self.board.show(ui, &around, &mut follow);
                    if let Some(url) = self.board.take_want() {
                        self.fetch(&url, |app| &mut app.board.trails.old);
                    }
                    if let Some(url) = self.board.take_member_want() {
                        self.fetch(&url, |app| &mut app.board.drawer.read);
                    }
                    let folded = self.board.take_save();
                    let save = folded.map(|value| Effect::Save(board::cards::FOLDED, value));
                    self.effects.extend(save);
                }
                Some(Screen::Messages) => {
                    let density = self.messages.density();
                    reload = self.messages.show(ui, self.cut, &mut follow);
                    // 続きは、足が見えた時だけ読む（足は、描いた時に分かる）。
                    more = self.messages.more_url();
                    if self.messages.density() != density {
                        let density = self.messages.density().to_owned();
                        self.effects.push(Effect::Save(messages::DENSITY, density));
                    }
                }
                Some(Screen::Pages) => {
                    let links = self.links.data();
                    let effects = &mut self.effects;
                    reload = self.pages.show(ui, self.cut, links, &mut follow, effects);
                    more_pages = self.pages.more_url();
                }
                Some(Screen::Tasks) => reload = self.tasks.show(ui, now, self.cut, &mut follow),
                Some(Screen::Task(_)) => reload = self.task.show(ui, now, self.cut, &mut follow),
                _ => {
                    ui.label(t("no-screen"));
                    link::link(ui, &t("no-screen-home"), "/", &mut follow);
                }
            });
        // どの画面にも、右下の角に版と日時の透かし。
        mark::show(ui.ctx(), now);
        if reload {
            self.reload();
        }
        if let Some(url) = more {
            self.fetch(&url, |app| &mut app.messages.feed.more);
        }
        if let Some(url) = more_pages {
            self.fetch(&url, |app| &mut app.pages.feed.more);
        }
        for follow in follow {
            self.follow(follow);
        }
        if let Some(changes) = changed {
            self.set_settings(changes.settings);
            if let Some(pick) = changes.skin {
                let skins = self.skins.data().map(|listing| &listing.skins);
                let id = pick.and_then(|n| Some(skins?.get(n)?.id.clone()));
                self.choose(id);
            }
            chosen = changes.lang;
            if changes.chime {
                self.effects.push(Effect::Chime(self.settings.tone()));
            }
            if let Some(asking) = changes.asking {
                self.asking = asking;
            }
            match changes.forget {
                Some(Forget::Group(group)) => self.forget_group(group),
                Some(Forget::All) => Group::ALL
                    .into_iter()
                    .for_each(|group| self.forget_group(group)),
                None => {}
            }
        }
        if chosen != self.lang {
            self.lang = chosen;
            self.effects.push(Effect::Lang(chosen));
            self.title();
            // 上流が断った訳の字は、取った時の言語に固まっているので、取り直す。
            self.reload();
        }
    }

    /// 知らせの来ない物（CI・額・メンバーの出入り）のために、`every` 秒ごとに読み直す。
    fn renew(&mut self, ui: &Ui, every: f64) {
        if !self.listening() || self.stale {
            return;
        }
        let time = ui.input(|input| input.time);
        let wait = *self.renewed.get_or_insert(time) + every - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after_secs(wait as f32);
        } else {
            self.stale = true;
        }
    }

    /// 上の帯に出す、今居るメンバーの数。数の出どころ（`/api/board`）は現況の画面の時だけ読むので、ほかの画面では出さない
    /// （前に開いた現況の答えが残っていても、古い数を見せない）。メンバーを読めていなければ出さない（「0」と見せない）。
    fn member_count(&self) -> Option<usize> {
        if self.screen != Some(Screen::Board) {
            return None;
        }
        let board = self.board.board.data()?;
        board.members.ready().map(Vec::len)
    }

    fn bar(&self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        // 項目の途中では折らない（入らなければ、項目ごと次の行へ）。
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        for screen in &SCREENS {
            let current = match &self.screen {
                // 課題の画面は、メッセージの内。
                Some(Screen::Tasks | Screen::Task(_)) => *screen == Screen::Messages,
                now => now.as_ref() == Some(screen),
            };
            tab(ui, &name(screen), current, &screen.path(), follow);
        }
        if let Some(links) = self.links.data() {
            ui.separator();
            for (name, href) in outside(links) {
                // token-usage-view は、移した使用量の画面の名で、local-issues-view は Issue links の名で、
                // resource-scheduler-view は CPU の割り当ての名で、glossary-view は用語集の名で出す。
                let label = match name {
                    TOKEN_USAGE_VIEW => t("nav-token-usage-view"),
                    LOCAL_ISSUES_VIEW => t("nav-local-issues-view"),
                    RESOURCE_SCHEDULER_VIEW => t("nav-resource-scheduler-view"),
                    GLOSSARY_VIEW => t("nav-glossary-view"),
                    _ => format!("{name} ↗"),
                };
                link(ui, &label, &format!("{href}/"), follow);
            }
        }
    }

    fn follow(&mut self, follow: Follow) {
        match follow {
            Follow::Go(href) => self.go(href),
            Follow::Open(href) => self.open(href),
            Follow::Copy(href) => self.effects.push(Effect::CopyUrl(href)),
        }
    }

    /// 移る。画面の path だけを、この画面の中で移り、ほかは新しいタブで開く。
    fn go(&mut self, href: String) {
        let (path, search) = href.split_once('?').unwrap_or((&href, ""));
        if Screen::parse(path).is_none() {
            self.open(href);
            return;
        }
        // 引数は、いつも同じ形に組み直す（ブラウザが返す URL とは、% で包む字が違うことが在る）。
        let query = query::parse(search);
        if (path, &query) == (&self.path, &self.query) {
            // 今と同じ URL は、ブラウザの link と同じく、履歴に積まずに読み直す。
            self.reload();
        } else {
            let (path, url) = (path.to_owned(), query::url(path, &query));
            self.moved(&path, url.split_once('?').map_or("", |(_, search)| search));
            self.effects.insert(0, Effect::Push(url));
        }
    }

    /// 新しいタブで開く。開くのは `http://`・`https://` の URL と、`/` で始まる path だけ（本文の中の `javascript:` などの
    /// 字を、画面ごとに気を付けなくても開かない）。
    fn open(&mut self, href: String) {
        if ["http://", "https://", "/"]
            .iter()
            .any(|head| href.starts_with(head))
        {
            self.effects.push(Effect::Open(href));
        }
    }
}

/// 画面の名。
fn name(screen: &Screen) -> String {
    match screen {
        Screen::Home => t("nav-home"),
        Screen::Board => t("nav-board"),
        Screen::Network => t("nav-network"),
        Screen::Messages => t("nav-messages"),
        Screen::Tasks | Screen::Task(_) => t("nav-tasks"),
        Screen::Pages => t("nav-pages"),
        Screen::Settings(_) => t("nav-settings"),
    }
}

/// 上の帯の歯車の幅（`parts::gear` の枠と同じ）。
const GEAR_WIDTH: f32 = 24.0;

/// 上の帯の画面（出す順）。
const SCREENS: [Screen; 5] = [
    Screen::Home,
    Screen::Board,
    Screen::Network,
    Screen::Pages,
    Screen::Messages,
];

/// 入口に出す、[`SCREENS`] の画面の説明。
fn about() -> [String; 5] {
    [
        String::new(),
        t("about-board"),
        t("about-network"),
        t("about-pages"),
        t("about-messages"),
    ]
}

/// 入口の、上流 1 つ。
/// 設定の「この画面について」: 画面と server の版・上流・外の link の先・説明書。見るだけ。
fn about_screen(ui: &mut Ui, home: &Home, links: Option<&Links>, follow: &mut Vec<Follow>) {
    let mine = env!("CARGO_PKG_VERSION");
    ui.label(t_with("about-version", [("version", mine.into())]));
    if !home.version.is_empty() && home.version != mine {
        // 開いたままの画面は、読み直すまで前の版で動く。
        let text = t_with(
            "about-server-newer",
            [("version", home.version.as_str().into())],
        );
        ui.label(RichText::new(text).color(colors(ui).warn));
    }
    heading(ui, t("home-services"));
    home.services.iter().for_each(|s| service(ui, s));
    if let Some(links) = links {
        heading(ui, t("about-links"));
        for (name, url) in outside(links) {
            ui.horizontal_wrapped(|ui| {
                ui.label(name);
                ui.label(url);
            });
        }
        for (name, _) in optional(links).filter(|(_, url)| url.is_none()) {
            ui.horizontal_wrapped(|ui| {
                ui.label(name);
                ui.label(t("about-link-unset"));
            });
        }
    }
    ui.add_space(6.0);
    link::link(ui, &t("about-docs"), &t("about-docs-url"), follow);
    link::link(ui, &t("home-licenses"), LICENSES, follow);
}

/// 上の帯に並べる外の画面（名と URL の頭）。設定に無い物は入れない。
fn outside(links: &Links) -> Vec<(&'static str, &str)> {
    let mut outside = vec![
        ("heptascope", links.heptascope.as_str()),
        ("authzdesk", links.authzdesk.as_str()),
    ];
    outside.extend(optional(links).filter_map(|(name, url)| Some((name, url?))));
    outside
}

/// 使用量の画面を移した先の名。
const TOKEN_USAGE_VIEW: &str = "token-usage-view";
/// 課題の結びを見る画面の名。
const LOCAL_ISSUES_VIEW: &str = "local-issues-view";
/// CPU の割り当ての画面の名。
const RESOURCE_SCHEDULER_VIEW: &str = "resource-scheduler-view";
/// 用語集の画面の名。
const GLOSSARY_VIEW: &str = "glossary-view";

/// 外の画面のうち、設定に無ければ link を出さない物（名と URL の頭）。並びは上の帯と同じ。
fn optional(links: &Links) -> impl Iterator<Item = (&'static str, Option<&str>)> {
    [
        ("stopwatch-view", links.stopwatch_view.as_deref()),
        ("four-keys-view", links.four_keys_view.as_deref()),
        (TOKEN_USAGE_VIEW, links.token_usage_view.as_deref()),
        (LOCAL_ISSUES_VIEW, links.local_issues_view.as_deref()),
        (
            "machine-metrics-view",
            links.machine_metrics_view.as_deref(),
        ),
        (
            RESOURCE_SCHEDULER_VIEW,
            links.resource_scheduler_view.as_deref(),
        ),
        (GLOSSARY_VIEW, links.glossary_view.as_deref()),
    ]
    .into_iter()
}

fn service(ui: &mut Ui, service: &Service) {
    let purpose = match service.id.as_str() {
        "castlist" => t("home-castlist"),
        "artifact-shelf" => t("home-artifact-shelf"),
        // 前の名（pagetray）の server の答えも受ける。
        "message-records" | "pagetray" => t("home-message-records"),
        "actions-stopwatch" => t("home-actions-stopwatch"),
        _ => String::new(),
    };
    let colors = colors(ui);
    let (status, color) = match &service.status {
        Status::Up { version } => (
            t_with("home-up", [("version", version.as_str().into())]),
            colors.good,
        ),
        Status::Down { why } => (t_with("home-down", [("why", text(why).into())]), colors.bad),
        Status::Unset => (t("home-unset"), colors.mute),
    };
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(&service.id).size(16.0));
            ui.label(RichText::new(purpose).color(colors.mute));
        });
        ui.label(RichText::new(status).color(color));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 開くのは_http_の_url_と_この_server_の_path_だけ() {
        let mut app = App::new(Lang::Ja, "/", "");
        app.take_effects();
        for href in ["javascript:alert(1)", "data:text/html,x", "file:///etc", ""] {
            app.follow(Follow::Go(href.to_owned()));
            app.follow(Follow::Open(href.to_owned()));
        }
        assert_eq!(app.take_effects(), []);
        for href in ["https://example.com/", "http://127.0.0.1:8804/", "/pages/"] {
            app.follow(Follow::Open(href.to_owned()));
            assert_eq!(app.take_effects(), [Effect::Open(href.to_owned())]);
        }
    }
}
