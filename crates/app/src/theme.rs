//! 画面の色と、egui の見た目の決まり。明るい組と暗い組を持ち、OS の設定に合わせる。
use egui::{
    Color32, Context, FontId, Stroke, Style, TextStyle, Theme, ThemePreference, Ui, Vec2, vec2,
};

/// 色の組。
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    /// 地（一覧・図の後ろ）。
    pub bg: Color32,
    /// 盤（上の帯・左の列）。
    pub panel: Color32,
    /// 部品。
    pub card: Color32,
    pub line: Color32,
    pub fg: Color32,
    /// 控えめな字。
    pub mute: Color32,
    /// 押せる字と、選んだ物。青は、押すと何かが起きる物だけに使う。
    pub accent: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// 図の、額の線。
    pub cost: Color32,
    /// 図の、記したデプロイと、推し量りのデプロイの棒。
    pub deploy: Color32,
    pub inferred: Color32,
    /// 推し量りを含む数の、升の地。
    pub inferred_ground: Color32,
    /// 探した字の地。
    pub found: Color32,
    /// 球の持ち手（Product Manager・Staff・TPM・課題のメンバー）。
    pub holders: [Color32; 4],
    /// 額の濃さの段（薄い・中ほど・濃い）。
    heat: [Color32; 3],
    /// 図の上に浮かべる板の、透けた地。
    pub glass: Glass,
}

/// 図の上に浮かべる板の地（図を描く GPU が、板の所の図をぼかして混ぜる）。図の地はどちらの組でもいつも暗いので、暗い組では
/// 暗い曇り硝子、明るい組では白い曇り硝子にする。後ろに明るい物が来ても字が読めるよう、地の明るさに限りを付ける。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// 混ぜる地の色と、その濃さ（0〜1）。
    pub ground: Color32,
    pub opacity: f32,
    /// 地の相対の明るさ（WCAG）の限り。暗い組では上の限り（これより明るくしない）、明るい組では下の限り。
    pub limit: f32,
    /// 明るい組（`limit` が下の限り）。
    pub light: bool,
}

impl Colors {
    /// 額の濃さの段（1〜3）の地の色。
    pub fn heat(&self, step: u8) -> Color32 {
        self.heat[usize::from(step.clamp(1, 3)) - 1]
    }
}

const DARK: Colors = Colors {
    bg: Color32::from_rgb(13, 16, 22),
    panel: Color32::from_rgb(20, 24, 32),
    card: Color32::from_rgb(28, 33, 44),
    line: Color32::from_rgb(48, 56, 72),
    fg: Color32::from_rgb(226, 232, 242),
    mute: Color32::from_rgb(138, 148, 166),
    accent: Color32::from_rgb(86, 168, 255),
    good: Color32::from_rgb(111, 211, 160),
    warn: Color32::from_rgb(240, 192, 96),
    bad: Color32::from_rgb(242, 140, 134),
    cost: Color32::from_rgb(51, 140, 237),
    deploy: Color32::from_rgb(0, 168, 136),
    inferred: Color32::from_rgb(210, 142, 5),
    inferred_ground: Color32::from_rgb(70, 54, 14),
    found: Color32::from_rgb(104, 78, 0),
    holders: [
        Color32::from_rgb(231, 102, 36),
        Color32::from_rgb(152, 135, 239),
        Color32::from_rgb(0, 168, 136),
        Color32::from_rgb(98, 110, 132),
    ],
    heat: [
        Color32::from_rgb(24, 38, 60),
        Color32::from_rgb(28, 58, 100),
        Color32::from_rgb(28, 82, 150),
    ],
    glass: Glass {
        ground: Color32::from_rgb(20, 24, 32),
        opacity: 0.5,
        // 灰 43 ほど。控えめな字（mute）が 4.64。shader の揺らぎと 8 bit の丸め（1/255）を見込んで、4.5 から余りを持たせた。
        limit: 0.024,
        light: false,
    },
};

const LIGHT: Colors = Colors {
    bg: Color32::from_rgb(255, 255, 255),
    panel: Color32::from_rgb(247, 248, 250),
    card: Color32::from_rgb(233, 237, 243),
    line: Color32::from_rgb(208, 214, 224),
    fg: Color32::from_rgb(29, 36, 48),
    mute: Color32::from_rgb(91, 101, 117),
    accent: Color32::from_rgb(33, 92, 173),
    good: Color32::from_rgb(31, 122, 77),
    warn: Color32::from_rgb(138, 90, 0),
    bad: Color32::from_rgb(179, 38, 30),
    cost: Color32::from_rgb(37, 125, 224),
    deploy: Color32::from_rgb(0, 149, 122),
    inferred: Color32::from_rgb(192, 120, 0),
    inferred_ground: Color32::from_rgb(255, 240, 200),
    found: Color32::from_rgb(255, 206, 64),
    holders: [
        Color32::from_rgb(217, 90, 20),
        Color32::from_rgb(106, 76, 226),
        Color32::from_rgb(0, 149, 122),
        Color32::from_rgb(130, 142, 160),
    ],
    heat: [
        Color32::from_rgb(232, 241, 253),
        Color32::from_rgb(198, 221, 250),
        Color32::from_rgb(150, 192, 243),
    ],
    glass: Glass {
        ground: Color32::from_rgb(247, 248, 250),
        opacity: 0.9,
        // 灰 240 ほど。いちばん明るい色の字（good）が 4.65（揺らぎと丸めの余りを持たせた）。
        limit: 0.87,
        light: true,
    },
};

/// 今の色の組。
pub fn colors(ui: &Ui) -> &'static Colors {
    of(ui.theme())
}

/// 組 `theme` の色。
pub fn of(theme: Theme) -> &'static Colors {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// 見た目を決める（起こす時に 1 度）。
pub fn apply(ctx: &Context) {
    ctx.set_theme(ThemePreference::System);
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |style| paint(style, of(theme)));
    }
}

fn paint(style: &mut Style, colors: &Colors) {
    let visuals = &mut style.visuals;
    visuals.panel_fill = colors.panel;
    visuals.window_fill = colors.panel;
    visuals.extreme_bg_color = colors.bg;
    visuals.override_text_color = Some(colors.fg);
    visuals.hyperlink_color = colors.accent;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.line);
    visuals.widgets.inactive.weak_bg_fill = colors.card;
    visuals.widgets.inactive.bg_fill = colors.card;
    visuals.selection.bg_fill = colors.accent.gamma_multiply(0.35);
    // 既定は 9 px で、控えめな字（時刻・数・注）が読みにくい。
    let small = FontId::proportional(11.0);
    style.text_styles.insert(TextStyle::Small, small);
    style.spacing.item_spacing = Vec2::splat(8.0);
    style.spacing.button_padding = vec2(8.0, 4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 相対の輝度（WCAG）。
    fn luminance(color: Color32) -> f32 {
        let channel = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn 字の色は_どの地の上でも読める() {
        // WCAG AA の、ふつうの大きさの字の線。
        for colors in [DARK, LIGHT] {
            for ground in [colors.bg, colors.panel, colors.card] {
                for (name, ink) in [
                    ("fg", colors.fg),
                    ("mute", colors.mute),
                    ("accent", colors.accent),
                    ("good", colors.good),
                    ("warn", colors.warn),
                    ("bad", colors.bad),
                ] {
                    let ratio = contrast(ink, ground);
                    assert!(ratio >= 4.5, "{name} と {ground:?}: {ratio:.2}");
                }
            }
            // 図の線と棒・球の持ち手の帯は、字でない物の線（3:1）。
            let bars = [colors.cost, colors.deploy, colors.inferred];
            for ink in bars.into_iter().chain(colors.holders) {
                assert!(contrast(ink, colors.panel) >= 3.0, "{ink:?}");
            }
            // 浮かぶ板の地: 後ろに何が来ても、地の明るさは限りの内に在る。いちばん読みにくいのは、限りちょうどの時。
            let glass = colors.glass;
            for ink in [
                colors.fg,
                colors.mute,
                colors.accent,
                colors.good,
                colors.warn,
                colors.bad,
            ] {
                let ink = luminance(ink);
                let ratio = if glass.light {
                    (glass.limit + 0.05) / (ink + 0.05)
                } else {
                    (ink + 0.05) / (glass.limit + 0.05)
                };
                assert!(ratio >= 4.5, "板の地の上の {ink:.3}: {ratio:.2}");
            }
            // 暗い組: 明るい物の無い所（図の地はほぼ黒）は、混ぜた色のまま透ける（限りが効くのは、後ろに明るい物が来た時だけ）。
            // 明るい組: 暗い図と混ぜた色は限りより暗いので、板の所はいつも限りまで白へ寄せる。混ぜるのは線形の色なので、
            // 明るさも線形に混ざる。
            let mixed = luminance(glass.ground) * glass.opacity;
            if glass.light {
                assert!(mixed < glass.limit, "{mixed}");
            } else {
                assert!(mixed <= glass.limit, "{mixed}");
            }
            // 推し量りを含む数の升。
            assert!(contrast(colors.fg, colors.inferred_ground) >= 4.5);
            // 探した字と、その地が周りから見分けられること。
            assert!(contrast(colors.fg, colors.found) >= 4.5);
            assert!(contrast(colors.found, colors.panel) >= 1.25);
            // 濃さの段の上に出す字と、段どうしの見分け。
            for step in 1..=3 {
                let ground = colors.heat(step);
                assert!(contrast(colors.fg, ground) >= 4.5, "{ground:?}");
                if step > 1 {
                    assert!(
                        contrast(ground, colors.heat(step - 1)) >= 1.15,
                        "{ground:?}"
                    );
                }
            }
        }
    }
}
