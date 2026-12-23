//! 手元の file を受ける所（wasm の時だけ）: 選ぶ窓（隠した `<input type="file">`）と、画面に落とした物。
//!
//! 落とす事は、ブラウザの window で聞く。eframe も canvas で聞くが、本文の枠を出している間は canvas に event が来ない。
use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};

use wasm_bindgen::prelude::*;
use web_sys::{Blob, DataTransfer, DragEvent, File, HtmlInputElement};

pub struct Chooser {
    input: HtmlInputElement,
    /// 受けた file と、一緒に落とした、受けない file の数。
    chosen: Receiver<(File, usize)>,
    /// 画面の上に、file を持って来ている。
    over: Rc<Cell<bool>>,
}

impl Chooser {
    pub fn new(ctx: &egui::Context) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or("window が無い")?;
        let document = window.document().ok_or("document が無い")?;
        let input: HtmlInputElement = document.create_element("input")?.dyn_into()?;
        input.set_type("file");
        input.set_hidden(true);
        document.body().ok_or("body が無い")?.append_child(&input)?;
        let (tell, chosen) = channel();
        let change = Closure::<dyn FnMut()>::new({
            let (input, tell, ctx) = (input.clone(), tell.clone(), ctx.clone());
            move || {
                if let Some(file) = input.files().and_then(|files| files.get(0)) {
                    tell.send((file, 0)).ok();
                }
                // 同じ file を、もう 1 度選べるようにする。
                input.set_value("");
                ctx.request_repaint();
            }
        });
        input.set_onchange(Some(change.as_ref().unchecked_ref()));

        let over = Rc::new(Cell::new(false));
        let drag = Closure::<dyn FnMut(DragEvent)>::new({
            let (over, ctx) = (over.clone(), ctx.clone());
            move |event: DragEvent| {
                let Some(data) = event.data_transfer().filter(has_files) else {
                    return;
                };
                event.stop_propagation();
                // 断らないと、ブラウザが、落とした file を画面の代わりに開く。
                event.prevent_default();
                let kind = event.type_();
                // 要素の境を越えただけの dragleave には、移った先が在る。
                let left = kind == "dragleave" && event.related_target().is_none();
                over.set(kind != "drop" && !left);
                if kind == "drop"
                    && let Some(files) = data.files()
                    && let Some(file) = files.get(0)
                {
                    tell.send((file, files.length() as usize - 1)).ok();
                }
                ctx.request_repaint();
            }
        });
        for name in ["dragover", "dragleave", "drop"] {
            let listener = drag.as_ref().unchecked_ref();
            window.add_event_listener_with_callback_and_bool(name, listener, true)?;
        }
        // 画面が在る間、ずっと聞く。
        change.forget();
        drag.forget();
        Ok(Self {
            input,
            chosen,
            over,
        })
    }

    /// 窓を開く（押した直後だけ、ブラウザが許す）。
    pub fn open(&self, accept: &str) {
        self.input.set_accept(accept);
        self.input.click();
    }

    /// 選んだか、落とした file と、一緒に落とした、受けない file の数。
    pub fn take(&self) -> Option<(File, usize)> {
        self.chosen.try_iter().last()
    }

    /// 画面の上に、file を持って来ているか。
    pub fn over(&self) -> bool {
        self.over.get()
    }
}

/// 字や link でなく、file を運んでいるか。
fn has_files(data: &DataTransfer) -> bool {
    data.types().includes(&"Files".into(), 0)
}

/// 中身。
pub async fn bytes(blob: &Blob) -> Result<Vec<u8>, JsValue> {
    let buffer = wasm_bindgen_futures::JsFuture::from(blob.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}
