//! ページの画面の、Key の file: 今ある file の並びと、file を上げる窓。
//!
//! 上げる物は、手元の file を読んだ時の中身。見本に出した物と、送る物が違う事は無い。
use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Align, Align2, Area, ColorImage, FontId, Frame, Id, Image, Label, Layout, Modal, Order,
    Response, RichText, ScrollArea, Sense, TextStyle, TextWrapMode, TextureHandle, TextureOptions,
    Ui, Vec2, vec2,
};
use lightboard_core::clock;
use lightboard_core::links::Links;
use lightboard_core::number::{bytes, count};
use lightboard_core::pages::{File, Files};
use lightboard_core::query;
use lightboard_core::text::Text;
use lightboard_core::upload::{self, Ready};

use crate::app::Effect;
use crate::i18n::{t, t_with, text};
use crate::link::{Follow, act, link};
use crate::pages::sent_by;
use crate::parts::{check, note};
use crate::remote::Failure;
use crate::theme::colors;

/// file 1 つの大きさの下限と、図の見本の大きさ。
const CARD: Vec2 = vec2(300.0, 60.0);
const THUMB: Vec2 = vec2(80.0, 56.0);
/// 見せる段の数（残りは、送って見る）。
const ROWS: f32 = 2.5;
/// 上げる窓の幅の上限と、見本のほかに要る高さ。見本は、写り込みを確かめられるように、画面に入る限り大きく出す。
const DIALOG: f32 = 1000.0;
const REST: f32 = 220.0;
/// 字の見本に出す長さ（バイト）。
const HEAD: usize = 64 * 1024;

/// Key の file の状態。
#[derive(Default)]
pub struct Shelf {
    /// 図の見本（鍵は、中継の URL）。
    pictures: HashMap<String, Picture>,
    upload: Option<Upload>,
    /// 上げられる種類と大きさの上限（並びは空）。
    rules: Option<Files>,
    /// 今、上げ終えた file。
    placed: Option<File>,
}

/// 図の見本。
enum Picture {
    /// 頼んで、まだ来ていない。
    Asked,
    /// 読めなかった。
    Missing,
    Read(ColorImage),
    Shown(TextureHandle),
}

impl Picture {
    fn new(picture: Option<ColorImage>) -> Self {
        picture.map_or(Self::Missing, Self::Read)
    }

    /// 描ける物（初めて描く時に、画面の側に渡す）。
    fn texture(&mut self, ui: &Ui, name: &str) -> Option<&TextureHandle> {
        if let Self::Read(image) = self {
            let image = std::mem::take(image);
            let texture = ui.ctx().load_texture(name, image, TextureOptions::LINEAR);
            *self = Self::Shown(texture);
        }
        match self {
            Self::Shown(texture) => Some(texture),
            _ => None,
        }
    }
}

/// 上げようとしている file。
struct Upload {
    id: u64,
    /// 手元での名と、大きさ。
    original: String,
    size: i64,
    /// 上げられる物の名と種類か、上げられない訳。
    ready: Result<Ready, Text>,
    /// 一緒に落とした、受けなかった file の数。
    left: usize,
    /// 読んだ中身。読めるまでは無い。
    body: Option<Arc<Vec<u8>>>,
    sample: Sample,
    /// 秘密が写っていないかを、見た。
    reviewed: bool,
    /// 鍵の盤の焦点を、印に移した。
    focused: bool,
    sending: bool,
    failed: Option<Text>,
    /// 答えが無く、置かれたかもしれない。
    unsure: bool,
}

/// 上げる前の見本。
enum Sample {
    None,
    /// 図と、元の大きさ（点の数）。
    Picture(Picture, Vec2),
    /// 頭の字と、その先が在るか。
    Text(String, bool),
}

impl Shelf {
    /// 読めた並びの決まり（種類と大きさの上限）を覚える。どの Key でも同じなので、次に並びを読めない間も、選べる。
    pub fn learn(&mut self, files: &Files) {
        let known =
            |rules: &Files| (&rules.types, rules.max_bytes) == (&files.types, files.max_bytes);
        if !self.rules.as_ref().is_some_and(known) {
            self.rules = Some(Files {
                files: Vec::new(),
                ..files.clone()
            });
        }
    }

    /// ほかの Key の棚。覚えた決まりだけを継ぐ。
    pub fn next(self) -> Self {
        Self {
            rules: self.rules,
            ..Self::default()
        }
    }

    /// 手元の file を選ぶ窓に出す、上げられる種類（まだ知らなければ、空の字で、絞らない）。
    fn accept(&self) -> String {
        let types = self.rules.iter().flat_map(|rules| &rules.types);
        let kinds: Vec<_> = types.map(|kind| format!(".{}", kind.ext)).collect();
        kinds.join(",")
    }

    /// 手元の file を選んだ（落とした）。中身を読むなら `true`（読んだら [`Self::taken`] に渡す）。
    /// `left` は、一緒に落とした、受けない file の数。
    pub fn chosen(&mut self, id: u64, (original, size): (&str, i64), left: usize) -> bool {
        if self.upload.as_ref().is_some_and(|upload| upload.sending) {
            return false;
        }
        let ready = match &self.rules {
            Some(rules) => upload::check(rules, original, size),
            None => Err(Text::new("upload-not-yet")),
        };
        let read = ready.is_ok();
        self.placed = None;
        self.upload = Some(Upload {
            id,
            original: original.to_owned(),
            size,
            ready,
            left,
            body: None,
            sample: Sample::None,
            reviewed: false,
            focused: false,
            sending: false,
            failed: None,
            unsure: false,
        });
        read
    }

    /// 選んだ file の中身（読めなければ無い）と、図ならその見本。
    pub fn taken(&mut self, id: u64, body: Option<Vec<u8>>, picture: Option<ColorImage>) {
        let Some(upload) = self.upload.as_mut().filter(|upload| upload.id == id) else {
            return;
        };
        let (Some(body), Ok(ready)) = (body, &upload.ready) else {
            upload.ready = Err(Text::new("upload-unreadable"));
            return;
        };
        upload.sample = if let Some(picture) = picture {
            let whole = picture.source_size();
            Sample::Picture(Picture::Read(picture), whole)
        } else if ready.media.starts_with("image/") || ready.media == "application/pdf" {
            Sample::None
        } else {
            let head = String::from_utf8_lossy(&body[..body.len().min(HEAD)]);
            Sample::Text(head.into_owned(), body.len() > HEAD)
        };
        upload.body = Some(Arc::new(body));
    }

    /// 上げた答えを受ける。file の並びを読み直すなら `true`。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> bool {
        let sending = |upload: &&mut Upload| upload.sending && upload.id == id;
        let Some(upload) = self.upload.as_mut().filter(sending) else {
            return false;
        };
        upload.sending = false;
        match answer {
            Ok(body) => {
                self.placed = serde_json::from_slice(body).ok();
                self.upload = None;
                true
            }
            Err(failure) => {
                upload.failed = Some(failure.why());
                // 置き場が断ったのでなければ、置き終えて、答えだけが届かなかった事が在る。
                upload.unsure =
                    !matches!(failure, Failure::Answered { status, .. } if *status < 500);
                upload.unsure
            }
        }
    }

    /// 図の見本が届いた（読めなければ無い）。
    pub fn pictured(&mut self, url: &str, picture: Option<ColorImage>) {
        if let Some(asked) = self.pictures.get_mut(url) {
            *asked = Picture::new(picture);
        }
    }

    /// 上げる窓の様子の名（ブラウザの試験が読む）。
    pub fn state(&self) -> &'static str {
        match &self.upload {
            None if self.placed.is_some() => "placed",
            None => "",
            Some(upload) if upload.sending => "sending",
            Some(upload) if upload.failed.is_some() => "failed",
            Some(upload) if upload.ready.is_err() => "refused",
            Some(upload) if upload.body.is_none() => "reading",
            Some(upload) if upload.reviewed => "reviewed",
            Some(_) => "ready",
        }
    }

    /// `project` の `key` の file を並べる。
    pub fn show(
        &mut self,
        ui: &mut Ui,
        (project, key): (&str, &str),
        files: &Files,
        links: Option<&Links>,
        follow: &mut Vec<Follow>,
        effects: &mut Vec<Effect>,
    ) {
        ui.horizontal_wrapped(|ui| {
            let n = files.files.len() as i64;
            let title = t_with("files-heading", [("count", count(n).into())]);
            ui.label(RichText::new(title).size(17.0));
            if ui.button(t("files-upload")).clicked() {
                effects.push(Effect::Choose(self.accept()));
            }
            note(ui, t("files-drop-hint"));
            if files.cut {
                note(ui, t("files-cut"));
            }
        });
        if let Some(file) = &self.placed {
            ui.horizontal_wrapped(|ui| {
                let done = t_with("upload-done", [("path", file.reference().into())]);
                ui.label(RichText::new(done).color(colors(ui).good));
                copy(ui, file);
            });
        }
        if !files.files.is_empty() {
            let gap = ui.spacing().item_spacing.x;
            let width = ui.available_width();
            let columns = (((width + gap) / (CARD.x + gap)) as usize).max(1);
            let card = vec2((width + gap) / columns as f32 - gap, CARD.y);
            let rows = files.files.len().div_ceil(columns);
            ScrollArea::vertical()
                .id_salt("files")
                .max_height(ROWS * (CARD.y + ui.spacing().item_spacing.y))
                .auto_shrink([false, true])
                .show_rows(ui, CARD.y, rows, |ui, shown| {
                    for row in files
                        .files
                        .chunks(columns)
                        .skip(shown.start)
                        .take(shown.len())
                    {
                        ui.horizontal(|ui| {
                            for file in row {
                                let image =
                                    file.is_image().then(|| image_url(project, key, &file.name));
                                self.card(ui, card, file, image, links, follow, effects);
                            }
                        });
                    }
                });
        }
        ui.separator();
    }

    /// file 1 つ: 見本と、名・大きさ・時刻・役割・送り手。
    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        file: &File,
        image: Option<String>,
        links: Option<&Links>,
        follow: &mut Vec<Follow>,
        effects: &mut Vec<Effect>,
    ) {
        let href = links.map(|links| format!("{}{}", links.artifact_shelf, file.path));
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_size(size);
            let thumb = self.thumb(ui, file, image, effects);
            if let Some(href) = &href {
                act(&thumb, href, follow);
            }
            ui.vertical(|ui| {
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
                match &href {
                    Some(href) => {
                        link(ui, &file.name, href, follow).on_hover_text(&file.name);
                    }
                    None => {
                        ui.label(&file.name);
                    }
                }
                let when = clock::local(file.created_at);
                let about = format!("{} ・ {when} ・ {}", bytes(file.size), file.role);
                let about = RichText::new(about).small().color(colors(ui).mute);
                ui.label(about).on_hover_text(clock::iso(file.created_at));
                ui.horizontal(|ui| {
                    copy(ui, file);
                    if let Some(sender) = &file.sender {
                        sent_by(ui, sender, follow);
                    }
                });
            });
        });
    }

    /// 図の見本。図でない物と、読めない物は、拡張子の字。
    fn thumb(
        &mut self,
        ui: &mut Ui,
        file: &File,
        image: Option<String>,
        effects: &mut Vec<Effect>,
    ) -> Response {
        let (rect, response) = ui.allocate_exact_size(THUMB, Sense::click());
        ui.painter().rect_filled(rect, 4.0, colors(ui).card);
        let picture = image.map(|url| {
            let picture = self.pictures.entry(url.clone()).or_insert_with(|| {
                effects.push(Effect::Picture(url.clone()));
                Picture::Asked
            });
            (url, picture)
        });
        let loading = matches!(picture, Some((_, Picture::Asked)));
        if let Some(texture) = picture.and_then(|(url, picture)| picture.texture(ui, &url)) {
            let size = fit(texture.resolution_vec2(), THUMB);
            let at = Align2::CENTER_CENTER.align_size_within_rect(size, rect);
            Image::new((texture.id(), size)).paint_at(ui, at);
        } else if !loading {
            let ext = file.name.rsplit('.').next().unwrap_or_default();
            let font = FontId::proportional(15.0);
            let ink = colors(ui).mute;
            ui.painter()
                .text(rect.center(), Align2::CENTER_CENTER, ext, font, ink);
        }
        response
    }

    /// 画面の上に file を持って来ている間、落とすと起きる事を出す（Key を選んでいなければ、選ぶように言う）。
    pub fn over(&self, ui: &Ui, key: Option<&str>) {
        if self.upload.is_some() || ui.input(|input| input.raw.hovered_files.is_empty()) {
            return;
        }
        Area::new(Id::unique("files-drop"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).inner_margin(24.0).show(ui, |ui| {
                    let drop = match key {
                        Some(key) => t_with("files-drop", [("key", key.into())]),
                        None => t("files-drop-nowhere"),
                    };
                    ui.label(RichText::new(drop).size(17.0));
                });
            });
    }

    /// 上げる窓: 見本を見て、秘密が写っていないかを確かめてから、送る。file の並びを読めない間も出す（置き場が応えない時ほど、
    /// 「置かれたかもしれない」が要る）。
    pub fn dialog(&mut self, ui: &Ui, (project, key): (&str, &str), effects: &mut Vec<Effect>) {
        let accept = self.accept();
        let Some(upload) = &mut self.upload else {
            return;
        };
        let shown = Modal::new(Id::unique("files-dialog")).show(ui.ctx(), |ui| {
            ui.set_width(DIALOG.min(ui.ctx().content_rect().width() - 40.0));
            let title = t_with("upload-title", [("key", key.into())]);
            ui.label(RichText::new(title).size(17.0));
            upload.contents(ui);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if upload.send(ui) {
                    effects.extend(upload.sent(project, key));
                }
                let rest = ui.add_enabled_ui(!upload.sending, |ui| {
                    if ui.button(t("upload-other")).clicked() {
                        effects.push(Effect::Choose(accept.clone()));
                    }
                    ui.button(t("upload-cancel")).clicked()
                });
                rest.inner
            })
            .inner
        });
        if (shown.inner || shown.should_close()) && !upload.sending {
            self.upload = None;
        }
    }
}

impl Upload {
    /// 名・大きさと、見本か、上げられない訳。
    fn contents(&mut self, ui: &mut Ui) {
        let size = bytes(self.size);
        if self.left > 0 {
            let left = t_with("upload-left", [("count", count(self.left as i64).into())]);
            ui.label(RichText::new(left).color(colors(ui).warn));
        }
        let ready = match &self.ready {
            Ok(ready) => ready,
            Err(why) => {
                note(ui, format!("{} ・ {size}", self.original));
                ui.label(RichText::new(text(why)).color(colors(ui).bad));
                return;
            }
        };
        let names = t_with(
            "upload-names",
            [
                ("original", self.original.as_str().into()),
                ("size", size.into()),
                ("name", ready.name.as_str().into()),
            ],
        );
        note(ui, names);
        if self.body.is_none() {
            ui.label(t("upload-reading"));
            return;
        }
        let height = (ui.ctx().content_rect().height() - REST).max(THUMB.y);
        match &mut self.sample {
            Sample::Picture(picture, whole) => {
                if let Some(texture) = picture.texture(ui, "upload") {
                    let most = vec2(ui.available_width(), height);
                    let size = fit(texture.resolution_vec2(), most);
                    ui.image((texture.id(), size));
                    // 画面の 1 点に、図の何点が入っているか。
                    if whole.x > size.x * ui.pixels_per_point() + 1.0 {
                        let [width, height] = [whole.x, whole.y].map(|side| count(side as i64));
                        let shrunk = t_with(
                            "upload-shrunk",
                            [("width", width.into()), ("height", height.into())],
                        );
                        ui.label(RichText::new(shrunk).color(colors(ui).warn));
                    }
                }
            }
            Sample::Text(head, more) => {
                Frame::new()
                    .fill(colors(ui).card)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // 長い行も切らずに折る。
                        ScrollArea::vertical().max_height(height).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let text = RichText::new(head.as_str()).monospace();
                            ui.add(Label::new(text).wrap_mode(TextWrapMode::Wrap));
                        });
                    });
                if *more {
                    let more = t_with("upload-head", [("size", bytes(HEAD as i64).into())]);
                    ui.label(RichText::new(more).color(colors(ui).warn));
                }
            }
            Sample::None => {
                ui.label(RichText::new(t("upload-unseen")).color(colors(ui).warn));
            }
        }
        if let Some(why) = &self.failed {
            let why = t_with("upload-failed", [("why", text(why).into())]);
            ui.label(RichText::new(why).color(colors(ui).bad));
            if self.unsure {
                ui.label(t("upload-check"));
            }
        }
        ui.add_enabled_ui(!self.sending, |ui| {
            let check = check(ui, &mut self.reviewed, t("upload-reviewed"));
            if !self.focused {
                // 鍵の盤だけでも、印（Space）→ 送る（Tab と Enter）と進める。
                check.request_focus();
                self.focused = true;
            }
        });
    }

    /// 送る釦。押したら `true`。
    fn send(&self, ui: &mut Ui) -> bool {
        let label = if self.sending {
            t("upload-sending")
        } else {
            t("upload-send")
        };
        let ready = self.body.is_some() && self.reviewed && !self.sending;
        ui.add_enabled(ready, egui::Button::new(label)).clicked()
    }

    /// 送る。
    fn sent(&mut self, project: &str, key: &str) -> Option<Effect> {
        let (Ok(ready), Some(body)) = (&self.ready, &self.body) else {
            return None;
        };
        self.sending = true;
        self.failed = None;
        let path = format!("/api/artifact-shelf/projects/{project}/keys/{key}/files");
        Some(Effect::Upload {
            id: self.id,
            url: query::url(&path, &[("name".to_owned(), ready.name.clone())]),
            media: ready.media.clone(),
            body: body.clone(),
        })
    }
}

/// 図の中継の URL。
fn image_url(project: &str, key: &str, name: &str) -> String {
    format!("/api/artifact-shelf/files/{project}/{key}/{name}")
}

/// 参照の path を写す釦。
fn copy(ui: &mut Ui, file: &File) {
    let path = file.reference();
    let label = RichText::new(t("files-copy"))
        .small()
        .color(colors(ui).accent);
    let hint = t_with("files-copy-hint", [("path", path.as_str().into())]);
    if ui.link(label).on_hover_text(hint).clicked() {
        ui.ctx().copy_text(path);
    }
}

/// `size` を、形を保って `most` に収めた大きさ（大きくはしない）。
fn fit(size: Vec2, most: Vec2) -> Vec2 {
    let scale = (most / size).min_elem().min(1.0);
    size * scale
}
