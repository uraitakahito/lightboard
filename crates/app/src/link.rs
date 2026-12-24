//! link。ブラウザの link と同じ手で動かす: クリックで移り、中クリックと修飾つきのクリックで新しいタブに開き、右クリックの
//! menu から URL を写せる。
use egui::accesskit::Role;
use egui::{Button, Response, RichText, Ui, WidgetInfo, WidgetText, vec2};

use crate::i18n::t;
use crate::theme::colors;

/// link を使って、したいこと。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Follow {
    /// 移る（外の URL なら、新しいタブで開く）。
    Go(String),
    /// 新しいタブで開く。
    Open(String),
    /// URL を写す。
    Copy(String),
}

/// 上の帯の項目（今の画面なら `selected`）。
pub fn tab(ui: &mut Ui, label: &str, selected: bool, href: &str, follow: &mut Vec<Follow>) {
    let response = ui.add(Button::selectable(selected, label));
    response.widget_info(|| WidgetInfo::selected(Role::Link, ui.is_enabled(), selected, label));
    act(&response, href, follow);
}

/// 絞り込みの候補（右に件数。空なら出さない。今の絞りなら `selected`）。`about` は、重ねると出す、縮めない名。
pub fn choice(
    ui: &mut Ui,
    label: &str,
    about: &str,
    count: &str,
    selected: bool,
    href: &str,
    follow: &mut Vec<Follow>,
) {
    let number = RichText::new(count).small().color(colors(ui).mute);
    let button = Button::selectable(selected, label)
        .right_text(number)
        .truncate()
        .min_size(vec2(ui.available_width(), 0.0));
    let response = ui.add(button).on_hover_text(about);
    let name = [label, count].join(" ");
    let name = name.trim_end();
    response.widget_info(|| WidgetInfo::selected(Role::Link, ui.is_enabled(), selected, name));
    act(&response, href, follow);
}

/// 字の link。
pub fn link(ui: &mut Ui, label: &str, href: &str, follow: &mut Vec<Follow>) -> Response {
    let label = RichText::new(label).color(colors(ui).accent);
    link_as(ui, label, href, follow)
}

/// 色を付け終えた字の link。
pub fn link_as(
    ui: &mut Ui,
    label: impl Into<WidgetText>,
    href: &str,
    follow: &mut Vec<Follow>,
) -> Response {
    let response = ui.link(label);
    act(&response, href, follow);
    response
}

/// `response` を、`href` への link として動かす。
pub fn act(response: &Response, href: &str, follow: &mut Vec<Follow>) {
    press(response, href, follow);
    menu(response, href, follow);
}

/// 押したら `href` へ移る（Ctrl か Cmd を押していれば、新しいタブで開く）。
pub fn press(response: &Response, href: &str, follow: &mut Vec<Follow>) {
    if response.clicked_with_open_in_background() {
        follow.push(Follow::Open(href.to_owned()));
    } else if response.clicked() {
        follow.push(Follow::Go(href.to_owned()));
    }
}

/// 右のボタンのメニュー（新しいタブで開く・URL を写す）。出している間は、毎回呼ぶ。
pub fn menu(response: &Response, href: &str, follow: &mut Vec<Follow>) {
    response.context_menu(|ui| {
        if ui.button(t("link-open")).clicked() {
            follow.push(Follow::Open(href.to_owned()));
            ui.close();
        }
        if ui.button(t("link-copy")).clicked() {
            follow.push(Follow::Copy(href.to_owned()));
            ui.close();
        }
    });
}
