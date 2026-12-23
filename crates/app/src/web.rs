//! ブラウザの入口（wasm の時だけ）。`boot.js` が [`WebHandle`] を作り、canvas を渡して起こす。
//!
//! ここは薄い層: 開いた URL と言語を画面に渡し、画面が頼むこと（[`Effect`]）を行い、答えを渡す。
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use wasm_bindgen::prelude::*;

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
                    Ok(Box::new(Shell::new(&cc.egui_ctx)))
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
    answers: (Sender<Answer>, Receiver<Answer>),
    /// ブラウザの戻る・進むが起きた印。
    popped: Rc<Cell<bool>>,
    /// `popstate` の聞き手（落とすと外れるので、持っておく）。
    _popstate: Closure<dyn FnMut()>,
    /// `<body>` の `data-` に書いた様子。
    written: RefCell<BTreeMap<&'static str, String>>,
}

impl Shell {
    fn new(ctx: &egui::Context) -> Self {
        let popped = Rc::new(Cell::new(false));
        let popstate = Closure::new({
            let (popped, ctx) = (popped.clone(), ctx.clone());
            move || {
                popped.set(true);
                ctx.request_repaint();
            }
        });
        if let Some(window) = web_sys::window() {
            let listener = popstate.as_ref().unchecked_ref();
            if let Err(error) = window.add_event_listener_with_callback("popstate", listener) {
                log::error!("戻る・進むを聞けない: {error:?}");
            }
        }
        let (path, search) = here();
        Self {
            app: App::new(lang(), &path, &search),
            answers: channel(),
            popped,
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok((id, answer)) = self.answers.1.try_recv() {
            self.app.answered(id, answer);
        }
        if self.popped.take() {
            let (path, search) = here();
            self.app.moved(&path, &search);
        }
        // 1970 年からのミリ秒（小数）。i64 に収まる。
        self.app.ui(ui, js_sys::Date::now() as i64);
        let ctx = ui.ctx().clone();
        for effect in self.app.take_effects() {
            self.perform(effect, &ctx);
        }
        self.report();
    }
}

fn document() -> Option<web_sys::HtmlDocument> {
    web_sys::window()?.document()?.dyn_into().ok()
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
