//! 新着の知らせ（`GET /api/events`。SSE）へのつなぎ（wasm の時だけ）。
//!
//! - つなぐのは、聞く画面が見えている間だけ。HTTP/1.1 では、ブラウザが同じ相手につなぐ数が、タブをみな合わせて 6 本までで、
//!   流れは 1 本を使い続ける。隠れたタブも持ち続けると、タブを増やした時に、ほかの読みが進まなくなる。
//! - 流れが切れただけなら、`EventSource` が自分でつなぎ直す。流れでない答え（上流が止まっている間の 503）だとそこでやめるので、
//!   少し待って、新しくつなぐ。
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use wasm_bindgen::prelude::*;
use web_sys::{Event, EventSource, MessageEvent};

use crate::app::{EVENTS, Notice};

const PATH: &str = "/api/events";
/// 新しくつなぐまで待つ長さ。
const RETRY: Duration = Duration::from_secs(3);

/// 開いた流れ 1 本。落とすと閉じる。
struct Stream {
    source: EventSource,
    /// 聞き手（落とすと外れるので、持っておく）。
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.source.close();
    }
}

pub struct Live {
    stream: Rc<RefCell<Option<Stream>>>,
    notices: (Sender<Notice>, Receiver<Notice>),
    /// 流れが、つなぎ直しをやめた時刻（ミリ秒）。
    ended: Rc<Cell<Option<f64>>>,
    /// タブが隠れた・見えたの聞き手。
    _visibility: Closure<dyn FnMut()>,
}

impl Live {
    pub fn new(ctx: &egui::Context) -> Self {
        let stream = Rc::new(RefCell::new(None));
        // 隠れたタブでは画面を描かないので、閉じるのはここでする。見えたら、描く所（[`Self::keep`]）がつなぐ。
        let visibility = Closure::new({
            let (stream, ctx) = (stream.clone(), ctx.clone());
            move || {
                if hidden() {
                    stream.take();
                } else {
                    ctx.request_repaint();
                }
            }
        });
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            let listener = visibility.as_ref().unchecked_ref();
            let added = document.add_event_listener_with_callback("visibilitychange", listener);
            if let Err(error) = added {
                log::error!("タブが隠れたかを聞けない: {error:?}");
            }
        }
        Self {
            stream,
            notices: channel(),
            ended: Rc::default(),
            _visibility: visibility,
        }
    }

    /// 聞くなら（`wanted`）つなぎ、聞かないなら閉じる。画面を描くたびに呼ぶ。
    pub fn keep(&self, wanted: bool, ctx: &egui::Context) {
        if !wanted || hidden() {
            self.stream.take();
            self.ended.set(None);
            return;
        }
        if let Some(ended) = self.ended.get() {
            let left = RETRY.as_secs_f64() - (js_sys::Date::now() - ended) / 1000.0;
            if left > 0.0 {
                ctx.request_repaint_after_secs(left as f32);
                return;
            }
            self.ended.set(None);
            self.stream.take();
        }
        if self.stream.borrow().is_none() {
            match self.open(ctx) {
                Ok(stream) => *self.stream.borrow_mut() = Some(stream),
                Err(error) => {
                    log::error!("新着の知らせにつなげない: {error:?}");
                    self.ended.set(Some(js_sys::Date::now()));
                }
            }
        }
    }

    /// 届いた物を取り出す。
    pub fn take(&self) -> impl Iterator<Item = Notice> + '_ {
        self.notices.1.try_iter()
    }

    fn open(&self, ctx: &egui::Context) -> Result<Stream, JsValue> {
        let source = EventSource::new(PATH)?;
        let tell = || {
            let (notices, ctx) = (self.notices.0.clone(), ctx.clone());
            move |notice: Notice| {
                notices.send(notice).ok();
                ctx.request_repaint();
            }
        };
        let mut listeners: Vec<Closure<dyn FnMut(Event)>> = Vec::new();
        let tell_opened = tell();
        let opened = Closure::new(move |_| tell_opened(Notice::Opened));
        source.set_onopen(Some(opened.as_ref().unchecked_ref()));
        listeners.push(opened);
        let failed = Closure::new({
            let (source, ended) = (source.clone(), self.ended.clone());
            let tell = tell();
            move |_| {
                // 聞き手の中で流れを落とすと、動いている聞き手も落ちる。印だけ付け、落とすのは次に描く時。
                if source.ready_state() == EventSource::CLOSED {
                    ended.set(Some(js_sys::Date::now()));
                }
                tell(Notice::Closed);
            }
        });
        source.set_onerror(Some(failed.as_ref().unchecked_ref()));
        listeners.push(failed);
        for name in EVENTS {
            let tell = tell();
            let heard = Closure::new(move |event: Event| {
                let data = event.dyn_ref::<MessageEvent>().map(MessageEvent::data);
                let data = data.and_then(|data| data.as_string()).unwrap_or_default();
                tell(Notice::Event(name.to_owned(), data));
            });
            source.add_event_listener_with_callback(name, heard.as_ref().unchecked_ref())?;
            listeners.push(heard);
        }
        Ok(Stream {
            source,
            _listeners: listeners,
        })
    }
}

fn hidden() -> bool {
    let document = web_sys::window().and_then(|window| window.document());
    document.is_some_and(|document| document.hidden())
}
