//! ページの本文の枠（wasm の時だけ）。canvas の下に iframe を 1 つ置き、画面が空けた所（`EmbeddedView`）に合わせる。
//!
//! - 本文は、置き場（artifact-shelf）の HTML。`sandbox="allow-scripts"` だけを付けるので、lightboard の画面・cookie・
//!   localStorage には触れず、窓も開けず、上の画面を移せない。
//! - ページを替える時は、iframe ごと作り直す（`src` を替えると、ブラウザの戻るが、画面でなく枠の中を戻す）。
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use egui::{Context, EmbeddedViewOutput};
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event, MouseEvent};

use crate::app::PageView;
use crate::pages::BODY;

pub struct PageFrame {
    views: eframe::EmbeddedViews,
    /// 出している iframe と、その URL と、書いた style。
    shown: Option<(Element, String, String)>,
    /// マウスが、このタブの外に在る。
    away: Rc<Cell<bool>>,
}

impl PageFrame {
    pub fn new(ctx: &Context, views: eframe::EmbeddedViews) -> Self {
        let away = Rc::new(Cell::new(true));
        if let Err(error) = watch(ctx, &away) {
            log::error!("マウスの出入りを聞けない: {error:?}");
        }
        Self {
            views,
            shown: None,
            away,
        }
    }

    /// 画面が 1 枚描けるたびに呼ぶ。`views` は、画面が空けた所。
    pub fn place(&mut self, ctx: &Context, page: Option<PageView>, views: &[EmbeddedViewOutput]) {
        let view = views.iter().find(|view| view.id == egui::Id::unique(BODY));
        let (Some(PageView { url, title }), Some(view)) = (page, view) else {
            self.remove();
            return;
        };
        if self
            .shown
            .as_ref()
            .is_none_or(|(_, shown, _)| *shown != url)
        {
            self.remove();
            match self.open(&url, &title) {
                Ok(frame) => self.shown = Some((frame, url, String::new())),
                Err(error) => {
                    log::error!("本文の枠を置けない: {error:?}");
                    return;
                }
            }
        }
        let zoom = ctx.zoom_factor();
        let rect = view.rect * zoom;
        self.left(ctx);
        // 枠の上に持って来た file も、画面が受ける。枠はほかの origin の物で、持って来た事を画面に知らせないので、マウスが
        // 外に在る間から、枠に受けさせないでおく（file は、外から持って来る）。
        let dragged = ctx.input(|input| !input.raw.hovered_files.is_empty());
        let pointer = if dragged || self.away.get() {
            "none"
        } else {
            "auto"
        };
        // 地の色を決めていないページが、画面の暗い地に黒い字で出ないように、白い地を敷く。
        let style = format!(
            "position: absolute; left: {}px; top: {}px; width: {}px; height: {}px; border: 0; background: #fff; \
             z-index: {}; pointer-events: {};",
            rect.min.x,
            rect.min.y,
            rect.width(),
            rect.height(),
            view.z_index,
            pointer,
        );
        if let Some((frame, _, written)) = &mut self.shown
            && *written != style
        {
            if let Err(error) = frame.set_attribute("style", &style) {
                log::error!("本文の枠を動かせない: {error:?}");
            }
            *written = style;
        }
    }

    /// 枠の中に焦点が在る間は、ほかの窓に移っても、画面に知らせが来ない。1 秒ごとに、タブの焦点が残っているかを見る。
    fn left(&self, ctx: &Context) {
        let document = web_sys::window().and_then(|window| window.document());
        let Some((document, (frame, ..))) = document.zip(self.shown.as_ref()) else {
            return;
        };
        if self.away.get() || document.active_element().as_ref() != Some(frame) {
            return;
        }
        if document.has_focus().unwrap_or(true) {
            ctx.request_repaint_after(Duration::from_secs(1));
        } else {
            self.away.set(true);
        }
    }

    fn open(&self, url: &str, title: &str) -> Result<Element, JsValue> {
        let container = self.views.container()?;
        let document = container
            .owner_document()
            .ok_or_else(|| JsValue::from_str("文書が無い"))?;
        let frame = document.create_element("iframe")?;
        frame.set_attribute("sandbox", "allow-scripts")?;
        frame.set_attribute("title", title)?;
        frame.set_attribute("src", url)?;
        container.append_child(&frame)?;
        Ok(frame)
    }

    fn remove(&mut self) {
        if let Some((frame, _, _)) = self.shown.take() {
            frame.remove();
        }
    }
}

/// マウスがタブの外に在るかを、`away` に書き続ける。出た事が分からない時（枠の上から出た時）は、ほかの窓に移った事で決める。
fn watch(ctx: &Context, away: &Rc<Cell<bool>>) -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("window が無い")?;
    let document = window.document().ok_or("document が無い")?;
    let (ctx, away) = (ctx.clone(), away.clone());
    let heard = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        let now = match event.type_().as_str() {
            // 枠の中に焦点が移った時も来る。その時は、タブの焦点は残っている。
            "blur" => away.get() || !document.has_focus().unwrap_or(true),
            // 要素の境を越えただけなら、移った先が在る。
            "mouseout" => event
                .dyn_ref::<MouseEvent>()
                .is_some_and(|event| event.related_target().is_none()),
            _ => false,
        };
        if away.replace(now) != now {
            ctx.request_repaint();
        }
    });
    for name in ["blur", "mouseout", "mousemove", "wheel"] {
        let listener = heard.as_ref().unchecked_ref();
        window.add_event_listener_with_callback_and_bool(name, listener, true)?;
    }
    // 画面が在る間、ずっと聞く。
    heard.forget();
    Ok(())
}
