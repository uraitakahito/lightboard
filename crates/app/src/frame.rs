//! ページの本文の枠（wasm の時だけ）。canvas の下に iframe を 1 つ置き、画面が空けた所（`EmbeddedView`）に合わせる。
//!
//! - 本文は、置き場（artifact-shelf）の HTML。`sandbox="allow-scripts"` だけを付けるので、lightboard の画面・cookie・
//!   localStorage には触れず、窓も開けず、上の画面を移せない。
//! - ページを替える時は、iframe ごと作り直す（`src` を替えると、ブラウザの戻るが、画面でなく枠の中を戻す）。
use egui::{Context, EmbeddedViewOutput};
use wasm_bindgen::JsValue;
use web_sys::Element;

use crate::app::PageView;
use crate::pages::BODY;

pub struct PageFrame {
    views: eframe::EmbeddedViews,
    /// 出している iframe と、その URL と、書いた style。
    shown: Option<(Element, String, String)>,
}

impl PageFrame {
    pub fn new(views: eframe::EmbeddedViews) -> Self {
        Self { views, shown: None }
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
        // 枠の上に持って来た file も、画面が受ける（枠はほかの origin の物で、落とした事を画面に知らせない）。
        let dragged = ctx.input(|input| !input.raw.hovered_files.is_empty());
        let pointer = if dragged { "none" } else { "auto" };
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
