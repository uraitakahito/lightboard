//! 図の見た目の表（スキン）: 役割ごとの色と形。
//!
//! 現況と時系列の図は、役割の色と形を、ここの表（[`Skin`]）から引く（[`Role::color`]・[`Role::form`] が [`current`] を読む）。
//! 表は、言語（[`crate::i18n`]）と同じく、今の 1 つを thread ごとに持つ。置かなければ [`Skin::STANDARD`]（同梱の見た目）。
use std::cell::Cell;

use egui::Color32;

use crate::network::stage::Role;
use crate::scene::Form;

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
        Role::Human => Form::Diamond,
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
