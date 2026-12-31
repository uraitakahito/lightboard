//! 窓の右下の角に出す、画面の版と今の日時の透かし（「lightboard 1.33.0 · 2026-12-30 23:41:07 JST」）。画面の写しから、
//! どの版の・いつの画面かが分かるように（版は roster の t-6hm3 で CEO が選んだ案 B、日時は AI-135 で CEO が選んだ案 B）。
//!
//! どの画面でも、[`crate::App::ui`] が画面を描いた後に 1 度描く。版は画面（wasm）に build の時に埋めた物
//! （`/healthz` の `version` と同じ `Cargo.toml` の値。開いたままの古い tab では、その画面の版が写る）。
//! 日時は描いた時の時刻を、画面のほかの時刻と同じ日本時間で秒まで出し、「JST」を添える。秒が進むように、次の秒の
//! 境目に描き直しを頼む（egui は札だけを描き直せないので、画面全体を 1 秒に 1 度描き直す。隠れたタブは描かない）。
//! 中身の欄（真ん中の欄と、右か下に出る欄）は下に [`ROOM`] の余白を取り、現況の下の板も [`ROOM`] だけ上げるので、
//! 巻き物を終わりまで巻いても、最後の行が透かしの下に入らない。
use std::time::Duration;

use egui::{Align2, Area, Context, Frame, Id, Label, Margin, Order, RichText, Theme, vec2};
use lightboard_core::clock;

use crate::i18n::t_with;
use crate::theme::of;

/// 窓の下の端から、透かしのために空けておく高さ（透かしの四角と、その上の隙間）。中身の欄の下の余白と、
/// 現況の下の板の上げ幅は、みなこの値から引く。字で書いた値で、透かしの四角（今は窓の下から約 18px）からは
/// 引いていない。試験（`tests/mark.rs`）が、透かしの四角がこの内に収まるかをどの画面でも見るので、
/// 字の大きさや余白を替えて越えたら、この値も上げる。
pub const ROOM: f32 = 24.0;
/// 透かしの四角の右下の角を、窓の右下の角からどれだけ離すか（右の端は、巻き棒にかからないように）。
const EDGE: egui::Vec2 = vec2(16.0, 3.0);
/// 透かしの字の大きさ。
const SIZE: f32 = 11.0;

/// 透かしの `Area` の id（試験が、浮かべた板と分けるため）。
pub fn id() -> Id {
    Id::unique("version-mark")
}

/// 下に [`ROOM`] の余白を足した枠（中身の欄の枠 `frame` から）。
pub fn roomy(frame: Frame) -> Frame {
    let margin = frame.inner_margin;
    frame.inner_margin(Margin {
        bottom: ROOM as i8,
        ..margin
    })
}

/// 透かしを描く。`now` は今の時刻（UNIX のミリ秒）。窓・popup・tooltip より下、画面の中身（panel）と現況の板と同じか上の層に
/// 置く。押しは下へ通す。
pub fn show(ctx: &Context, now: i64) {
    let theme = ctx.theme();
    let colors = of(theme);
    // 字は補いの字の色を薄めて透かしにする。明るい画面は、同じ薄さでは読みにくいので、濃く残す。
    let ink = colors.mute.gamma_multiply(match theme {
        Theme::Dark => 0.6,
        Theme::Light => 0.85,
    });
    let text = t_with(
        "version-mark",
        [
            ("version", env!("CARGO_PKG_VERSION").into()),
            ("time", clock::local(now).into()),
        ],
    );
    ctx.request_repaint_after(next_second(now));
    Area::new(id())
        .order(Order::Middle)
        .interactable(false)
        // 初めて出る時に薄い所から現れる動きは要らない（撮った時が途中だと、字が読めないほど薄く写る）。
        .fade_in(false)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(ctx.content_rect().right_bottom() - EDGE)
        .show(ctx, |ui| {
            // 地は透けない（下を通る字が版の番号に混ざると、読み違える）。
            Frame::new()
                .fill(colors.panel)
                .corner_radius(3)
                .inner_margin(Margin::symmetric(4, 1))
                .show(ui, |ui| {
                    ui.add(Label::new(RichText::new(text).size(SIZE).color(ink)).extend());
                });
        });
}

/// 次の秒の境目までの長さ（ちょうど境目なら 1 秒）。
pub fn next_second(now: i64) -> Duration {
    Duration::from_millis(u64::try_from(1000 - now.rem_euclid(1000)).unwrap_or(1000))
}
