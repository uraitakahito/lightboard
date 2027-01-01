//! 図の見た目の表（スキン）: 役割ごとの色と形。
//!
//! 現況と時系列の図は、役割の色と形を、ここの表（[`Skin`]）から引く（[`Role::color`]・[`Role::form`] が [`current`] を読む）。
//! 表は、言語（[`crate::i18n`]）と同じく、今の 1 つを thread ごとに持つ。置かなければ [`Skin::STANDARD`]（同梱の見た目）。
use std::cell::Cell;

use egui::Color32;
use lightboard_core::skins::{Body, Unread};

use crate::board::rules::{Rules, Slot};
use crate::i18n::t;
use crate::network::stage::Role;
use crate::network::view::GROUND;
use crate::scene::Form;

/// スキンの色が、図の地（[`GROUND`]）に対して満たす見分けの比（WCAG の字の比）。満たさない色は読まない。
pub const CONTRAST: f32 = 4.5;

/// 役割の数（[`Role::ALL`] と同じ）。
const ROLES: usize = Role::ALL.len();

/// 見た目の表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skin {
    /// 役割の色と形（[`Role`] の並びの順）。
    colors: [Color32; ROLES],
    forms: [Form; ROLES],
}

impl Skin {
    /// 同梱の見た目。色は、人・TPM・メンバー・Staff が、色の見え方が違う人にも見分けられる組。ほかは、形で見分ける。
    pub const STANDARD: Self = {
        let mut skin = Self {
            colors: [Color32::BLACK; ROLES],
            forms: [Form::Sphere; ROLES],
        };
        let mut n = 0;
        while n < ROLES {
            let role = Role::ALL[n];
            skin.colors[role as usize] = standard_color(role);
            skin.forms[role as usize] = standard_form(role);
            n += 1;
        }
        skin
    };

    pub fn color(&self, role: Role) -> Color32 {
        self.colors[role as usize]
    }

    pub fn form(&self, role: Role) -> Form {
        self.forms[role as usize]
    }

    /// 役割 `role` の色を替えた表。
    #[must_use]
    pub fn with_color(mut self, role: Role, color: Color32) -> Self {
        self.colors[role as usize] = color;
        self
    }

    /// 役割 `role` の形を替えた表。
    #[must_use]
    pub fn with_form(mut self, role: Role, form: Form) -> Self {
        self.forms[role as usize] = form;
        self
    }
}

impl Default for Skin {
    fn default() -> Self {
        Self::STANDARD
    }
}

const fn standard_color(role: Role) -> Color32 {
    match role {
        Role::Tpm => Color32::from_rgb(242, 214, 75),
        // TPM と同じ黄の、濃い方（形は宝石で、TPM の立方体と分ける）。
        Role::Director => Color32::from_rgb(230, 168, 34),
        Role::SoftwareEngineer => Color32::from_rgb(134, 197, 255),
        Role::StaffEngineer => Color32::from_rgb(138, 92, 240),
        Role::TechLead => Color32::from_rgb(224, 85, 159),
        Role::DevopsEngineer => Color32::from_rgb(18, 161, 124),
        Role::SustainingEngineer => Color32::from_rgb(184, 162, 122),
        Role::Auditor => Color32::from_rgb(178, 205, 84),
        // 水色（形は輪で、Software Engineer の水の青の球と分ける）。
        Role::ManagingEditor => Color32::from_rgb(64, 224, 240),
        Role::Human => Color32::from_rgb(240, 122, 52),
        Role::Unknown => Color32::from_rgb(138, 147, 163),
    }
}

const fn standard_form(role: Role) -> Form {
    match role {
        Role::Tpm => Form::Cube,
        Role::Director => Form::Gem,
        Role::SoftwareEngineer | Role::Unknown => Form::Sphere,
        Role::StaffEngineer => Form::Pyramid,
        Role::TechLead => Form::Disc,
        Role::DevopsEngineer => Form::Pillar,
        Role::SustainingEngineer => Form::Capsule,
        Role::Auditor => Form::Down,
        Role::ManagingEditor => Form::Torus,
        Role::Human => Form::Diamond,
    }
}

/// 2 つの色の見分けの比（WCAG。1〜21）。
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |color: Color32| {
        let part = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// スキンに書く役割の名（roster の役の字と同じ。人は `human`、役の分からない者は `unknown`）。
pub fn role_named(name: &str) -> Option<Role> {
    match name {
        "human" => Some(Role::Human),
        "unknown" => Some(Role::Unknown),
        _ => Some(Role::named("ai", Some(name))).filter(|role| *role != Role::Unknown),
    }
}

/// スキンに書く形の名。
pub fn form_named(name: &str) -> Option<Form> {
    Some(match name {
        "sphere" => Form::Sphere,
        "cube" => Form::Cube,
        "pyramid" => Form::Pyramid,
        "inverted-pyramid" => Form::Down,
        "disc" => Form::Disc,
        "pillar" => Form::Pillar,
        "capsule" => Form::Capsule,
        "diamond" => Form::Diamond,
        "gem" => Form::Gem,
        "torus" => Form::Torus,
        _ => return None,
    })
}

/// スキンを読めなかった訳の字。
pub fn unread_text(why: Unread) -> String {
    match why {
        Unread::Reserved => t("skin-unread-reserved"),
        Unread::NoFile => t("skin-unread-no-file"),
        Unread::TooLarge => t("skin-unread-too-large"),
        Unread::Shape => t("skin-unread-shape"),
        Unread::SignName => t("skin-unread-sign-name"),
        Unread::SignFile => t("skin-unread-sign-file"),
        Unread::Total => t("skin-unread-total"),
    }
}

/// `#rrggbb` の色。
fn color_of(text: &str) -> Option<Color32> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some(Color32::from_rgb(r, g, b))
}

/// スキンの欄（`skin.json`）を読んだ物。既定は、標準の見た目。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub skin: Skin,
    /// 図の割り当て（`rules` の欄が在る時だけ。書いていない置き場は既定）。
    pub rules: Option<Rules>,
    /// 合わずに読まなかった欄（`colors.tpm` の形。その 1 つだけ標準のまま）。
    pub ignored: Vec<String>,
}

/// スキンの欄を読む。知らない役割・形・置き場・項目の名、`#rrggbb` でない色、図の地に対して [`CONTRAST`] を満たさない色は、
/// その 1 つだけ読まずに標準のままにし、欄の名を [`Read::ignored`] に挙げる。
pub fn read(body: &Body) -> Read {
    let mut skin = Skin::STANDARD;
    let mut ignored = Vec::new();
    for (name, value) in &body.colors {
        let color = color_of(value).filter(|color| contrast(*color, GROUND) >= CONTRAST);
        match role_named(name).zip(color) {
            Some((role, color)) => skin = skin.with_color(role, color),
            None => ignored.push(format!("colors.{name}")),
        }
    }
    for (name, value) in &body.forms {
        match role_named(name).zip(form_named(value)) {
            Some((role, form)) => skin = skin.with_form(role, form),
            None => ignored.push(format!("forms.{name}")),
        }
    }
    let mut rules = Rules::STANDARD;
    for (slot, item) in &body.rules {
        let known = Slot::ALL.into_iter().find(|known| known.id() == slot);
        if known.is_some_and(|slot| slot.items().iter().any(|known| known.id() == item)) {
            rules = rules.named(slot, item);
        } else {
            ignored.push(format!("rules.{slot}"));
        }
    }
    Read {
        skin,
        rules: (!body.rules.is_empty()).then_some(rules),
        ignored,
    }
}

thread_local! {
    static SKIN: Cell<Skin> = const { Cell::new(Skin::STANDARD) };
}

/// 今の見た目の表。
pub fn current() -> Skin {
    SKIN.with(Cell::get)
}

/// 今の見た目の表を置く。
pub fn set(skin: Skin) {
    SKIN.with(|now| now.set(skin));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 置かなければ同梱の見た目で_役割の色と形はそこから引く() {
        assert_eq!(current(), Skin::STANDARD);
        assert_eq!(Skin::default(), Skin::STANDARD);
        for role in Role::ALL {
            assert_eq!(role.color(), Skin::STANDARD.color(role));
            assert_eq!(role.form(), Skin::STANDARD.form(role));
        }
        assert_eq!(Role::Tpm.color(), Color32::from_rgb(242, 214, 75));
        assert_eq!(Role::Human.color(), Color32::from_rgb(240, 122, 52));
        assert_eq!(Role::Auditor.form(), Form::Down);
        assert_eq!(Role::Unknown.form(), Form::Sphere);
    }

    #[test]
    fn 役割の色はどれも違い_表の場所は役割ごとに_1_つ() {
        let mut colors: Vec<_> = Role::ALL
            .map(|role| Skin::STANDARD.color(role).to_array())
            .into();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), Role::ALL.len());
    }

    #[test]
    fn 同梱の役割の色は_どれも図の地に対して見分けの比を満たす() {
        for role in Role::ALL {
            let color = Skin::STANDARD.color(role);
            assert!(contrast(color, GROUND) >= CONTRAST, "{role:?}");
        }
        assert_eq!(Role::ManagingEditor.form(), Form::Torus);
    }

    fn body(json: &str) -> Body {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn スキンの欄は_役割と形と置き場の名で読み_書いていない物は標準のまま() {
        let read = read(&body(
            r##"{"colors":{"tpm":"#c9c2a0","human":"#FFFFFF"},"forms":{"staff-engineer":"cube","auditor":"inverted-pyramid"},
                "rules":{"height":"still","color":"model"}}"##,
        ));
        assert_eq!(read.ignored, Vec::<String>::new());
        assert_eq!(
            read.skin.color(Role::Tpm),
            Color32::from_rgb(0xc9, 0xc2, 0xa0)
        );
        assert_eq!(read.skin.color(Role::Human), Color32::WHITE);
        assert_eq!(read.skin.form(Role::StaffEngineer), Form::Cube);
        assert_eq!(read.skin.form(Role::Auditor), Form::Down);
        assert_eq!(
            read.skin.color(Role::Director),
            Skin::STANDARD.color(Role::Director)
        );
        let rules = read.rules.unwrap();
        assert_eq!(rules.get(Slot::Height).id(), "still");
        assert_eq!(rules.get(Slot::Color).id(), "model");
        assert_eq!(rules.get(Slot::Size), Slot::Size.standard());
        // 欄が無ければ、表は標準で、割り当ては無い（設定の選びを残す）。
        let empty = super::read(&Body::default());
        assert_eq!((empty.skin, empty.rules), (Skin::STANDARD, None));
    }

    #[test]
    fn 合わない欄は_その_1_つだけ読まず_欄の名を挙げる() {
        let read = read(&body(
            r##"{"colors":{"tpm":"#101010","staff-engineer":"red","nobody":"#ffffff","auditor":"#fff","human":"#00ff00"},
                "forms":{"tpm":"star","nobody":"cube","director":"sphere"},
                "rules":{"height":"model","nowhere":"role","color":"nothing","glow":"still"}}"##,
        ));
        assert_eq!(
            read.ignored,
            [
                "colors.auditor",
                "colors.nobody",
                "colors.staff-engineer",
                "colors.tpm",
                "forms.nobody",
                "forms.tpm",
                "rules.color",
                "rules.height",
                "rules.nowhere",
            ]
        );
        // 暗すぎる色（図の地に対して 4.5:1 を満たさない）は読まない。
        assert!(contrast(Color32::from_rgb(0x10, 0x10, 0x10), GROUND) < CONTRAST);
        assert_eq!(read.skin.color(Role::Tpm), Skin::STANDARD.color(Role::Tpm));
        assert_eq!(read.skin.color(Role::Human), Color32::from_rgb(0, 255, 0));
        assert_eq!(read.skin.form(Role::Tpm), Skin::STANDARD.form(Role::Tpm));
        assert_eq!(read.skin.form(Role::Director), Form::Sphere);
        let rules = read.rules.unwrap();
        assert_eq!(rules.get(Slot::Glow).id(), "still");
        assert_eq!(rules.get(Slot::Height), Slot::Height.standard());
    }

    #[test]
    fn 役割と形の名は_全ての役割と形に_1_つずつ在る() {
        let roles = [
            "human",
            "director",
            "tpm",
            "software-engineer",
            "staff-engineer",
            "tech-lead",
            "devops-engineer",
            "sustaining-engineer",
            "auditor",
            "managing-editor",
            "unknown",
        ];
        assert_eq!(roles.map(|name| role_named(name).unwrap()), Role::ALL);
        let forms = [
            "sphere",
            "cube",
            "pyramid",
            "inverted-pyramid",
            "disc",
            "pillar",
            "capsule",
            "diamond",
            "gem",
            "torus",
        ];
        assert_eq!(forms.map(|name| form_named(name).unwrap()), Form::ALL);
        assert_eq!(role_named("Tpm"), None);
        assert_eq!(form_named("Cube"), None);
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
    }

    #[test]
    fn 置いた表は_役割の色と形に効き_替えていない役割は同梱のまま() {
        let skin = Skin::STANDARD
            .with_color(Role::Tpm, Color32::from_rgb(1, 2, 3))
            .with_form(Role::StaffEngineer, Form::Cube);
        set(skin);
        assert_eq!(Role::Tpm.color(), Color32::from_rgb(1, 2, 3));
        assert_eq!(Role::StaffEngineer.form(), Form::Cube);
        assert_eq!(Role::Human.color(), Skin::STANDARD.color(Role::Human));
        assert_eq!(Role::Tpm.form(), Form::Cube);
        set(Skin::STANDARD);
        assert_eq!(current(), Skin::STANDARD);
    }
}
