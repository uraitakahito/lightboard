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
use crate::board::prop::Decode;
use crate::chooser::{self, Chooser};
use crate::frame::PageFrame;
use crate::live::{Live, hidden};
use crate::model::SIDE;
use crate::settings::{LANG_COOKIE, Tone};
use crate::unread::SEEN;
use crate::{App, Effect, Failure, Fetch, Lang, picture, scene, theme};
use crate::{settings, sound};

/// 開いたページに、`window.opener` も referrer も渡さない。
const OPEN_FEATURES: &str = "noopener,noreferrer";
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
                    if let Some(state) = &cc.wgpu_render_state {
                        scene::paint::install(state);
                    }
                    Ok(Box::new(Shell::new(cc)))
                }),
            )
            .await
    }
}

/// 頼んだ事の答えを、画面に渡す手。
type Answer = Box<dyn FnOnce(&mut App) + Send>;

/// 図の見本の点の数の上限（並びの見本と、上げる前の見本）。画面の 1 点に 2 点ある画面でも、ぼけない。
const THUMB: [u32; 2] = [160, 112];
const SAMPLE: [u32; 2] = [2000, 1600];

/// 画面と、それを外につなぐ物。
struct Shell {
    app: App,
    live: Live,
    frame: PageFrame,
    /// 手元の file を選ぶ窓（作れなければ無い）。
    chooser: Option<Chooser>,
    answers: (Sender<Answer>, Receiver<Answer>),
    /// ブラウザの戻る・進むが起きた印。
    popped: Rc<Cell<bool>>,
    /// ほかのタブが覚えた物（名と値）。
    /// ほかの tab が覚えた物（値）と、消した物（`None`）。
    saved: Receiver<(String, Option<String>)>,
    /// 「動きを減らす」の設定（聞けなければ無い）。
    calm: Option<web_sys::MediaQueryList>,
    /// 3D の図の絵を持っている。
    drawn: bool,
    /// `popstate` の聞き手（落とすと外れるので、持っておく）。
    _popstate: Closure<dyn FnMut()>,
    /// `<body>` の `data-` に書いた様子。
    written: RefCell<BTreeMap<&'static str, String>>,
    /// 音を鳴らす所（現況で初めて押された時に作る。押した時の扱いが、鳴らせるようにする）。
    audio: Rc<RefCell<Option<web_sys::AudioContext>>>,
    /// 今の画面が、押すと音を鳴らせるようにする画面か（[`App::wants_sound`]）。
    wants_sound: Rc<Cell<bool>>,
    /// `pointerdown` の聞き手（落とすと外れるので、持っておく）。
    _unlock: Closure<dyn FnMut()>,
    /// 鳴らした数（ブラウザの試験が、`data-rung` で読む）。
    rung: Cell<usize>,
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
        let audio = Rc::new(RefCell::new(None));
        let wants_sound = Rc::new(Cell::new(false));
        let unlock = hear_unlock(ctx, &audio, &wants_sound);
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
            frame: PageFrame::new(ctx, cc.embedded_views().clone()),
            chooser: Chooser::new(ctx)
                .inspect_err(|error| log::error!("file を選ぶ窓を作れない: {error:?}"))
                .ok(),
            answers: channel(),
            popped,
            saved: saved_elsewhere,
            calm: web_sys::window().and_then(|window| {
                window
                    .match_media("(prefers-reduced-motion: reduce)")
                    .ok()?
            }),
            drawn: false,
            _popstate: popstate,
            written: RefCell::default(),
            audio,
            wants_sound,
            _unlock: unlock,
            rung: Cell::new(0),
        }
    }

    fn perform(&self, effect: Effect, ctx: &egui::Context) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let done = match effect {
            Effect::Fetch(Fetch { id, url }) => {
                self.request(id, ehttp::Request::get(url), ctx);
                Ok(())
            }
            Effect::Upload {
                id,
                url,
                media,
                body,
            } => {
                let mut request = ehttp::Request::post(url, body.to_vec());
                request.headers = ehttp::Headers::new(&[("Content-Type", &media)]);
                self.request(id, request, ctx);
                Ok(())
            }
            Effect::Picture(url) => {
                self.later(ctx, async move {
                    let picture = picture::fetch(&url, THUMB).await;
                    let picture = picture
                        .inspect_err(|error| log::warn!("{url} の図を読めない: {error:?}"))
                        .ok();
                    move |app: &mut App| app.pictured(&url, picture)
                });
                Ok(())
            }
            Effect::Decode(Decode {
                model,
                index,
                media,
                body,
            }) => {
                self.later(ctx, async move {
                    let pixels = picture::pixels(&body, media, SIDE).await;
                    let pixels = pixels
                        .inspect_err(|error| log::warn!("モデルの絵 {index} を解けない: {error:?}"))
                        .ok();
                    move |app: &mut App| app.decoded(model, index, pixels)
                });
                Ok(())
            }
            Effect::Choose(accept) => {
                if let Some(chooser) = &self.chooser {
                    chooser.open(&accept);
                }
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
            Effect::Lang(lang) => remember(lang).and_then(|()| match window.local_storage() {
                // cookie には知らせが無いので、ほかのタブへは、これで届ける。
                Ok(Some(storage)) => storage.set_item(settings::LANG, lang.id()),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            }),
            Effect::Save(name, value) => match window.local_storage() {
                Ok(Some(storage)) => storage.set_item(name, &value),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            },
            Effect::Forget(name) => match window.local_storage() {
                Ok(Some(storage)) => storage.remove_item(name),
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            },
            Effect::Ring(names, tone) => self.ring(&window, &names, tone),
            Effect::Chime(tone) => match self.audio.borrow().as_ref() {
                // 鳴らせるのを待っている間でも、頼んでおけば、鳴らせるようになった時に鳴る。
                Some(audio) => rise(audio, tone),
                None => Ok(()),
            },
        };
        if let Err(error) = done {
            log::error!("ブラウザに頼めない: {error:?}");
        }
    }

    /// ブラウザが、今、音を鳴らさせるか。
    fn audible(&self) -> bool {
        let audio = self.audio.borrow();
        audio
            .as_ref()
            .is_some_and(|audio| audio.state() == web_sys::AudioContextState::Running)
    }

    /// 新しく増えた待ちを、ほかの tab がまだ鳴らしていなければ、覚えて鳴らす（回数は `tone` に従う）。
    fn ring(&self, window: &web_sys::Window, names: &[String], tone: Tone) -> Result<(), JsValue> {
        let audio = self.audio.borrow();
        let Some(audio) = audio.as_ref() else {
            return Ok(());
        };
        let storage = window.local_storage()?;
        let rung = storage
            .as_ref()
            .and_then(|storage| storage.get_item(sound::RUNG).ok()?);
        let Some(next) = sound::fresh(&rung.unwrap_or_default(), names, now()) else {
            return Ok(());
        };
        if let Some(storage) = storage {
            storage.set_item(sound::RUNG, &next)?;
        }
        rise(audio, tone)?;
        self.rung.set(self.rung.get() + 1);
        Ok(())
    }

    /// 待って、答えを画面に渡す。
    fn later<T>(&self, ctx: &egui::Context, answer: impl Future<Output = T> + 'static)
    where
        T: FnOnce(&mut App) + Send + 'static,
    {
        let (answers, ctx) = (self.answers.0.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            // 画面が無くなった後の答えは、捨てる。
            answers.send(Box::new(answer.await)).ok();
            ctx.request_repaint();
        });
    }

    /// 手元の file を選んだ（落とした）。画面が要ると言えば、中身を読んで渡す。
    fn chosen(&mut self, (file, left): (web_sys::File, usize), ctx: &egui::Context) {
        // 大きさは整数で、2^53 より小さい。
        let Some(id) = self.app.chosen(&file.name(), file.size() as i64, left) else {
            return;
        };
        self.later(ctx, async move {
            let body = chooser::bytes(&file).await;
            let body = body
                .inspect_err(|error| log::warn!("手元の file を読めない: {error:?}"))
                .ok();
            // 図でない物は、ここで断られる。
            let picture = picture::read(&file, SAMPLE).await.ok();
            move |app: &mut App| app.taken(id, body, picture)
        });
    }

    /// server に送り、答えを画面に渡す。
    fn request(&self, id: u64, request: ehttp::Request, ctx: &egui::Context) {
        let (answers, ctx) = (self.answers.0.clone(), ctx.clone());
        let url = request.url.clone();
        ehttp::fetch(request, move |response| {
            let answer = match response {
                Ok(response) if response.ok => Ok(response.bytes),
                Ok(response) => Err(Failure::Answered {
                    status: response.status,
                    body: response.bytes,
                }),
                Err(error) => {
                    log::warn!("{url} が答えない: {error}");
                    Err(Failure::Unreachable)
                }
            };
            // 画面が無くなった後の答えは、捨てる。
            let answer = move |app: &mut App| app.answered(id, answer);
            answers.send(Box::new(answer)).ok();
            ctx.request_repaint();
        });
    }

    /// 画面の様子を、`<body>` の `data-` に書く（替わった物だけ。ブラウザの試験が読む）。
    fn report(&self) {
        let Some(body) = document().and_then(|document| document.body()) else {
            return;
        };
        let mut status = self.app.status();
        status.insert("rung", self.rung.get().to_string());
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
        while let Ok(answer) = self.answers.1.try_recv() {
            answer(&mut self.app);
        }
        self.app.audible(self.audible());
        self.wants_sound.set(self.app.wants_sound());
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

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        for notice in self.live.take() {
            self.app.noticed(notice);
        }
        for (name, value) in self.saved.try_iter() {
            match value {
                // 見せ方は、選んだタブだけの物。開いたページと設定は、どのタブで替えても同じ物。
                Some(value) => {
                    let shared = [
                        SEEN,
                        sound::SOUND,
                        settings::SETTINGS,
                        settings::LANG,
                        settings::SKIN,
                    ];
                    if shared.contains(&name.as_str()) {
                        self.app.restore(&name, &value);
                    }
                }
                // 消した物は、見せ方でも手元を既定にする（そうしないと、この tab が次に覚え直す時に、古い値を書き戻す）。
                None => self.app.forget(&name),
            }
        }
        if self.popped.take() {
            let (path, search) = here();
            self.app.moved(&path, &search);
        }
        let ctx = ui.ctx().clone();
        if let Some(file) = self.chooser.as_ref().and_then(Chooser::take) {
            self.chosen(file, &ctx);
        }
        self.app
            .calm(self.calm.as_ref().is_some_and(|calm| calm.matches()));
        self.app.ui(ui, now());
        if self.drawn && !self.app.drawing() {
            frame.wgpu_render_state().map(scene::paint::release);
        }
        self.drawn = self.app.drawing();
        for effect in self.app.take_effects() {
            self.perform(effect, &ctx);
        }
        self.live.keep(self.app.listening(), &ctx);
        self.report();
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.chooser.as_ref().is_some_and(Chooser::over) {
            input.hovered_files = vec![egui::HoveredFile::default()];
        }
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let views = &output.platform_output.embedded_views;
        self.frame.place(ctx, self.app.page_view(), views);
    }
}

/// 「上がる 2 音」（659 Hz と 880 Hz の sine を、少し重ねて続ける）を、今から `tone` の大きさと回数で鳴らす（回の始めは
/// [`settings::Repeat::starts`]）。
fn rise(audio: &web_sys::AudioContext, tone: Tone) -> Result<(), JsValue> {
    let loudness = tone.volume.loudness();
    let now = audio.current_time();
    for start in tone.repeat.starts() {
        let begin = now + start;
        // 周波数・始め・長さ・減りきる時（秒）・強さ。
        for (frequency, at, length, decay, peak) in
            [(659.0, 0.0, 0.2, 0.18, 0.5), (880.0, 0.14, 0.35, 0.32, 0.5)]
        {
            note(audio, frequency, begin + at, length, decay, loudness * peak)?;
        }
    }
    Ok(())
}

/// sine の音 1 つを、`start`（秒）から `length` 秒、強さ `peak` で鳴らし、`decay` 秒で減らす。
fn note(
    audio: &web_sys::AudioContext,
    frequency: f32,
    start: f64,
    length: f64,
    decay: f64,
    peak: f32,
) -> Result<(), JsValue> {
    let sine = audio.create_oscillator()?;
    sine.set_type(web_sys::OscillatorType::Sine);
    sine.frequency().set_value(frequency);
    let gain = audio.create_gain()?;
    let loud = gain.gain();
    loud.set_value_at_time(0.0001, start)?;
    loud.exponential_ramp_to_value_at_time(peak, start + 0.01)?;
    loud.exponential_ramp_to_value_at_time(0.0001, start + decay)?;
    sine.connect_with_audio_node(&gain)?;
    gain.connect_with_audio_node(&audio.destination())?;
    sine.start_with_when(start)?;
    sine.stop_with_when(start + length)
}

/// 今の時刻（UNIX のミリ秒）。
fn now() -> i64 {
    // 小数の付いたミリ秒。i64 に収まる。
    js_sys::Date::now() as i64
}

/// 押した時に、音を鳴らせるようにする（`wants_sound` の画面だけ）。ブラウザ（とくに Safari）は、押した時の扱いの中で頼まないと、
/// 鳴らさせない事が在るので、egui の次の描きを待たずに、`pointerdown`・`keydown` の中で頼む。鳴らせるようになったら、描き直して印を替える。
fn hear_unlock(
    ctx: &egui::Context,
    audio: &Rc<RefCell<Option<web_sys::AudioContext>>>,
    wants_sound: &Rc<Cell<bool>>,
) -> Closure<dyn FnMut()> {
    let (ctx, audio, wants_sound) = (ctx.clone(), audio.clone(), wants_sound.clone());
    let listener = Closure::new(move || {
        if !wants_sound.get() {
            return;
        }
        let mut audio = audio.borrow_mut();
        let running =
            |audio: &web_sys::AudioContext| audio.state() == web_sys::AudioContextState::Running;
        if audio.as_ref().is_some_and(running) {
            return;
        }
        // 押した時の扱いの中で作ると、作った時にもう鳴らせる事が在る。
        let audio = match audio.as_ref() {
            Some(audio) => audio,
            None => match web_sys::AudioContext::new() {
                Ok(made) => audio.insert(made),
                Err(error) => return log::warn!("音を鳴らす所を作れない: {error:?}"),
            },
        };
        if running(audio) {
            return ctx.request_repaint();
        }
        let resumed = match audio.resume() {
            Ok(resumed) => wasm_bindgen_futures::JsFuture::from(resumed),
            Err(error) => return log::warn!("音を鳴らせるようにできない: {error:?}"),
        };
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(error) = resumed.await {
                log::warn!("音を鳴らせるようにできない: {error:?}");
            }
            ctx.request_repaint();
        });
    });
    if let Some(window) = web_sys::window() {
        let function = listener.as_ref().unchecked_ref();
        // eframe は canvas の上の押した事を先へ伝えないので、伝わる前（capture の段）に聞く。keyboard の押し（Space・Enter で
        // 釦を押す）も、ブラウザは押した事に数えるので、同じに聞く。
        for kind in ["pointerdown", "keydown"] {
            let heard = window.add_event_listener_with_callback_and_bool(kind, function, true);
            if let Err(error) = heard {
                log::error!("押した事（{kind}）を聞けない: {error:?}");
            }
        }
    }
    listener
}

/// ほかのタブが、覚える所（localStorage）に書いた物を聞く。
fn hear_saved(ctx: &egui::Context) -> Receiver<(String, Option<String>)> {
    let (tell, saved) = channel();
    let ctx = ctx.clone();
    let listener =
        Closure::<dyn FnMut(web_sys::StorageEvent)>::new(move |event: web_sys::StorageEvent| {
            // 名の無い知らせは、覚える所をみな空にした時（`clear()`）。lightboard は使わない。
            if let Some(name) = event.key() {
                tell.send((name, event.new_value())).ok();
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

/// 覚えた見せ方。読めない時（置き場を断つ設定など）は、無いのと同じ。
fn saved(name: &str) -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item(name).ok()?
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
