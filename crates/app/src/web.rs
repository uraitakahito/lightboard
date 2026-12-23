//! ブラウザの入口（wasm の時だけ）。`boot.js` が [`WebHandle`] を作り、canvas を渡して起こす。
//!
//! ここは薄い層: 開いた URL と言語を画面に渡し、画面が頼むこと（[`Effect`]）を行い、答えを渡す。
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use wasm_bindgen::prelude::*;

use crate::app::{AWAY, SAVED};
use crate::frame::PageFrame;
use crate::live::{Live, hidden};
use crate::unread::SEEN;
use crate::{App, Effect, Failure, Fetch, Lang, theme};

/// 開いたページに、`window.opener` も referrer も渡さない。
const OPEN_FEATURES: &str = "noopener,noreferrer";
/// 言語を覚える cookie（callboard と同じ名。server が上流に頼む言語にも使う）。
const LANG_COOKIE: &str = "callboard-lang";
const YEAR_SECONDS: u32 = 365 * 24 * 60 * 60;

/// JavaScript から起こす取っ手。
#[wasm_bindgen]
pub struct WebHandle {
    runner: eframe::WebRunner,
}

#[wasm_bindgen]
impl WebHandle {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        // 誤りを、ブラウザの console に出す（2 度目の初めは、何もしない）。
        eframe::WebLogger::init(log::LevelFilter::Warn).ok();
        Self {
            runner: eframe::WebRunner::new(),
        }
    }

    /// canvas に画面を出す。
    pub async fn start(&self, canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
        self.runner
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    theme::apply(&cc.egui_ctx);
                    Ok(Box::new(Shell::new(cc)))
                }),
            )
            .await
    }
}

/// 読みの答え（頼みの番号と、中身か訳）。
type Answer = (u64, Result<Vec<u8>, Failure>);

/// 画面と、それを外につなぐ物。
struct Shell {
    app: App,
    live: Live,
    frame: PageFrame,
    answers: (Sender<Answer>, Receiver<Answer>),
    /// ブラウザの戻る・進むが起きた印。
    popped: Rc<Cell<bool>>,
    /// ほかのタブが覚えた物（名と値）。
    saved: Receiver<(String, String)>,
    /// `popstate` の聞き手（落とすと外れるので、持っておく）。
    _popstate: Closure<dyn FnMut()>,
    /// `<body>` の `data-` に書いた様子。
    written: RefCell<BTreeMap<&'static str, String>>,
}

impl Shell {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let popped = Rc::new(Cell::new(false));
        let popstate = Closure::new({
            let (popped, ctx) = (popped.clone(), ctx.clone());
            move || {
                popped.set(true);
                ctx.request_repaint();
            }
        });
        keep_find_key();
        let saved_elsewhere = hear_saved(ctx);
        if let Some(window) = web_sys::window() {
            let listener = popstate.as_ref().unchecked_ref();
            if let Err(error) = window.add_event_listener_with_callback("popstate", listener) {
                log::error!("戻る・進むを聞けない: {error:?}");
            }
        }
        let (path, search) = here();
        let mut app = App::new(lang(), &path, &search);
        for name in SAVED {
            if let Some(value) = saved(name) {
                app.restore(name, &value);
            }
        }
        Self {
            app,
            live: Live::new(ctx),
            frame: PageFrame::new(cc.embedded_views().clone()),
            answers: channel(),
            popped,
            saved: saved_elsewhere,
            _popstate: popstate,
            written: RefCell::default(),
        }
    }

    fn perform(&self, effect: Effect, ctx: &egui::Context) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let done = match effect {
            Effect::Fetch(fetch) => {
                self.fetch(fetch, ctx);
                Ok(())
            }
            Effect::Push(url) => window
                .history()
                .and_then(|history| history.push_state_with_url(&JsValue::NULL, "", Some(&url))),
            Effect::Open(url) => window
                .open_with_url_and_target_and_features(&url, "_blank", OPEN_FEATURES)
                .map(|_| ()),
            Effect::CopyUrl(url) => {
                let origin = if url.starts_with('/') {
                    window.location().origin().unwrap_or_default()
                } else {
                    String::new()
                };
                ctx.copy_text(format!("{origin}{url}"));
                Ok(())
            }
            Effect::Title(title) => {
                if let Some(document) = window.document() {
                    document.set_title(&title);
                }
                Ok(())
            }
            Effect::Lang(lang) => remember(lang),
            Effect::Save(name, value) => match window.local_storage() {
                Ok(Some(storage)) => storage.set_item(&stored(name), &value),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            },
        };
        if let Err(error) = done {
            log::error!("ブラウザに頼めない: {error:?}");
        }
    }

    fn fetch(&self, fetch: Fetch, ctx: &egui::Context) {
        let (answers, ctx) = (self.answers.0.clone(), ctx.clone());
        ehttp::fetch(ehttp::Request::get(&fetch.url), move |response| {
            let answer = match response {
                Ok(response) if response.ok => Ok(response.bytes),
                Ok(response) => Err(Failure::Answered {
                    status: response.status,
                    body: response.bytes,
                }),
                Err(error) => {
                    log::warn!("{} を読めない: {error}", fetch.url);
                    Err(Failure::Unreachable)
                }
            };
            // 画面が無くなった後の答えは、捨てる。
            answers.send((fetch.id, answer)).ok();
            ctx.request_repaint();
        });
    }

    /// 画面の様子を、`<body>` の `data-` に書く（替わった物だけ。ブラウザの試験が読む）。
    fn report(&self) {
        let Some(body) = document().and_then(|document| document.body()) else {
            return;
        };
        let status = self.app.status();
        let mut written = self.written.borrow_mut();
        for (name, value) in &status {
            if written.get(name) != Some(value)
                && let Err(error) = body.dataset().set(name, value)
            {
                log::error!("data-{name} を書けない: {error:?}");
            }
        }
        *written = status;
    }
}

impl eframe::App for Shell {
    /// 描く前と、隠れたタブで呼ばれる（隠れている間は、[`Self::ui`] は呼ばれない）。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok((id, answer)) = self.answers.1.try_recv() {
            self.app.answered(id, answer);
        }
        let hidden = hidden();
        self.app.away(hidden, now());
        if hidden {
            for effect in self.app.take_effects() {
                self.perform(effect, ctx);
            }
            if self.app.counted() {
                ctx.request_repaint_after(Duration::from_millis(AWAY as u64));
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        for notice in self.live.take() {
            self.app.noticed(notice);
        }
        for (name, value) in self.saved.try_iter() {
            // 見せ方は、選んだタブだけの物。開いたページは、どのタブで開いても、読んだ物。
            if name == SEEN {
                self.app.restore(&name, &value);
            }
        }
        if self.popped.take() {
            let (path, search) = here();
            self.app.moved(&path, &search);
        }
        self.app.ui(ui, now());
        let ctx = ui.ctx().clone();
        for effect in self.app.take_effects() {
            self.perform(effect, &ctx);
        }
        self.live.keep(self.app.listening(), &ctx);
        self.report();
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let views = &output.platform_output.embedded_views;
        self.frame.place(ctx, self.app.page_view(), views);
    }
}

/// 今の時刻（UNIX のミリ秒）。
fn now() -> i64 {
    // 小数の付いたミリ秒。i64 に収まる。
    js_sys::Date::now() as i64
}

/// ほかのタブが、覚える所（localStorage）に書いた物を聞く。
fn hear_saved(ctx: &egui::Context) -> Receiver<(String, String)> {
    let (tell, saved) = channel();
    let ctx = ctx.clone();
    let listener =
        Closure::<dyn FnMut(web_sys::StorageEvent)>::new(move |event: web_sys::StorageEvent| {
            let name = event
                .key()
                .and_then(|key| Some(key.strip_prefix(STORED)?.to_owned()));
            if let (Some(name), Some(value)) = (name, event.new_value()) {
                tell.send((name, value)).ok();
                ctx.request_repaint();
            }
        });
    if let Some(window) = web_sys::window() {
        let function = listener.as_ref().unchecked_ref();
        if let Err(error) = window.add_event_listener_with_callback("storage", function) {
            log::error!("ほかのタブの覚えを聞けない: {error:?}");
        }
    }
    // 画面が在る間、ずっと聞く。
    listener.forget();
    saved
}

/// Cmd-F（Ctrl-F）で、ブラウザの「ページ内を検索」を開かせない（canvas の中の字は、見つからない。画面の「探す」に渡す）。
fn keep_find_key() {
    let listener =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|event: web_sys::KeyboardEvent| {
            let command = event.meta_key() || event.ctrl_key();
            if command && !event.alt_key() && event.key().eq_ignore_ascii_case("f") {
                event.prevent_default();
            }
        });
    if let Some(window) = web_sys::window() {
        let function = listener.as_ref().unchecked_ref();
        if let Err(error) = window.add_event_listener_with_callback("keydown", function) {
            log::error!("鍵を聞けない: {error:?}");
        }
    }
    // 画面が在る間、ずっと聞く。
    listener.forget();
}

fn document() -> Option<web_sys::HtmlDocument> {
    web_sys::window()?.document()?.dyn_into().ok()
}

/// 覚えた物の、localStorage の鍵の頭。
const STORED: &str = "lightboard-";

fn stored(name: &str) -> String {
    format!("{STORED}{name}")
}

/// 覚えた見せ方。読めない時（置き場を断つ設定など）は、無いのと同じ。
fn saved(name: &str) -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item(&stored(name)).ok()?
}

/// 今の URL の path と、`?…`。
fn here() -> (String, String) {
    let Some(location) = web_sys::window().map(|window| window.location()) else {
        return Default::default();
    };
    (
        location.pathname().unwrap_or_default(),
        location.search().unwrap_or_default(),
    )
}

/// 初めの言語（`boot.js` が `<html lang>` に書いた物）。
fn lang() -> Lang {
    document()
        .and_then(|document| document.document_element())
        .and_then(|html| html.get_attribute("lang"))
        .and_then(|id| Lang::parse(&id))
        .unwrap_or_default()
}

/// 選んだ言語を、cookie と `<html lang>` に書く。
fn remember(lang: Lang) -> Result<(), JsValue> {
    let Some(document) = document() else {
        return Ok(());
    };
    if let Some(html) = document.document_element() {
        html.set_attribute("lang", lang.id())?;
    }
    document.set_cookie(&format!(
        "{LANG_COOKIE}={}; path=/; max-age={YEAR_SECONDS}; samesite=lax",
        lang.id()
    ))
}
