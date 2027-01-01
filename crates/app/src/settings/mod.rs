//! 設定: browser に覚える、画面の好み（音・言語・見た目）。
//!
//! 値の型と、覚える所との読み書きは、ここだけでする。画面の部品は、[`Settings`] を読み、替えた値を渡すだけ。
//! - 音の入り切りは、前の版からの名 [`crate::sound::SOUND`]（`on`・`off`）のまま。
//! - 新しい値（大きさ・回数・鳴らす時・明暗・動き）は、1 つの名 [`SETTINGS`] に JSON でまとめる。読めない欄・知らない値の欄は、その欄だけ
//!   既定にする（壊れた値で、ほかの欄を失わない）。
//! - 言語は、server も読む cookie のまま（web の側）。ほかの tab へ届けるために、替えた時に [`LANG`] にも写す。
pub mod saved;
pub mod screen;

use egui::ThemePreference;
use lightboard_core::board::{DEFAULT_HOURS, HOURS};
use serde_json::{Map, Value, json};

use crate::Lang;
use crate::board::rules::{Rules, Slot};
use crate::sound::SOUND;

/// 新しい値を覚える名（localStorage）。
pub const SETTINGS: &str = "lightboard-settings";
/// 選んだ言語を、ほかの tab へ届けるために写す名（localStorage。読むのは cookie で、これは知らせだけに使う）。
pub const LANG: &str = "lightboard-lang";
/// 選んだスキン（folder の名）を覚える所の名。標準なら覚えない。
pub const SKIN: &str = "lightboard-skin";
/// 言語を覚える cookie（callboard と同じ名。server が上流に頼む言語にも使う。1 年）。
pub const LANG_COOKIE: &str = "callboard-lang";

/// 音の大きさ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Volume {
    Low,
    Middle,
    High,
}

impl Volume {
    pub const ALL: [Self; 3] = [Self::Low, Self::Middle, Self::High];

    /// 鳴らす強さ（0〜1）。中が前の版の決め打ちの 0.30。
    pub fn loudness(self) -> f32 {
        match self {
            Self::Low => 0.15,
            Self::Middle => 0.30,
            Self::High => 0.50,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Middle => "middle",
            Self::High => "high",
        }
    }
}

/// 1 度に鳴らす回数（「上がる 2 音」を何回続けるか）。止めるまで鳴らし続ける形は持たない（止める手が要るため）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Twice,
    Thrice,
}

impl Repeat {
    pub const ALL: [Self; 3] = [Self::Once, Self::Twice, Self::Thrice];

    /// 回数（覚える値も、この数）。
    pub fn times(self) -> u32 {
        match self {
            Self::Once => 1,
            Self::Twice => 2,
            Self::Thrice => 3,
        }
    }

    /// 回ごとの始め（鳴らし始めからの秒）。2 回目からは、前の回の始めから [`Self::GAP`] 秒後。
    pub fn starts(self) -> impl Iterator<Item = f64> {
        (0..self.times()).map(|round| f64::from(round) * Self::GAP)
    }

    /// 回の始めから次の回の始めまで（秒）。1 回は 0.49 秒で鳴り終わるので、0.3 秒ほど空く。
    pub const GAP: f64 = 0.8;

    fn of(times: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|repeat| u64::from(repeat.times()) == times)
    }
}

/// 鳴らし方（大きさと回数）。鳴らす所（web の側）へ、これを渡す。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub volume: Volume,
    pub repeat: Repeat,
}

/// 明暗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brightness {
    /// OS の設定に従う。
    System,
    Dark,
    Light,
}

impl Brightness {
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// 動き。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// OS の「動きを減らす」に従う。
    System,
    /// 減らす（OS の「動きを減らす」と同じ扱い）。
    Calm,
    /// 動かす。
    Moving,
}

impl Motion {
    pub const ALL: [Self; 3] = [Self::System, Self::Calm, Self::Moving];

    fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Calm => "calm",
            Self::Moving => "moving",
        }
    }
}

/// 現況の Director の段の形。既定は天球儀の環（CEO が選んだ。roster の t-nast の confirm-1）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Crown {
    /// 天球儀の環（手を動かしている者の数を、環の上の金の粒で）。
    #[default]
    Rings,
    /// 浮かぶ円盤と光の柱（Director への依頼の数を、円盤の縁の灯で）。
    Disc,
}

impl Crown {
    pub const ALL: [Self; 2] = [Self::Rings, Self::Disc];

    fn id(self) -> &'static str {
        match self {
            Self::Rings => "rings",
            Self::Disc => "disc",
        }
    }
}

/// 現況の片付いた仕事の粒の明るさ。既定は「ふつう」（local-103。HUMAN が選んだ。前の版までの明るさは「明るい」）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motes {
    /// 描かない。
    Off,
    Faint,
    #[default]
    Standard,
    /// 1.42.0 までの明るさ。
    Bright,
}

impl Motes {
    pub const ALL: [Self; 4] = [Self::Off, Self::Faint, Self::Standard, Self::Bright];

    fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Faint => "faint",
            Self::Standard => "standard",
            Self::Bright => "bright",
        }
    }

    /// 粒の明るさ（[`crate::scene::Ink`] の明るさ）。描かない時は無い。
    pub fn power(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Faint => Some(0.4),
            Self::Standard => Some(0.7),
            Self::Bright => Some(2.2),
        }
    }
}

/// 現況の GitHub の台座の長さ（時間。どちらも [`HOURS`] のどれか）。`shown` の内に動いた repo を並べ、`gray` の内に試みの
/// 無い塊を灰にする（local-101。HUMAN が分けて選べる形を選んだ）。灰にする長さは、並べる長さを越えない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plinth {
    shown: i64,
    gray: i64,
}

impl Default for Plinth {
    fn default() -> Self {
        Self {
            shown: DEFAULT_HOURS,
            gray: DEFAULT_HOURS,
        }
    }
}

impl Plinth {
    /// 並べる長さ（時間）。
    pub fn shown(self) -> i64 {
        self.shown
    }

    /// 灰にする長さ（時間）。
    pub fn gray(self) -> i64 {
        self.gray
    }

    /// 並べる長さを `hours` にした物（候補に無ければ替えない）。灰にする長さが越えれば、それも `hours` に下げる。
    pub fn with_shown(self, hours: i64) -> Self {
        if !HOURS.contains(&hours) {
            return self;
        }
        Self {
            shown: hours,
            gray: self.gray.min(hours),
        }
    }

    /// 灰にする長さを `hours` にした物（候補に無いか、並べる長さを越えれば替えない）。
    pub fn with_gray(self, hours: i64) -> Self {
        if !HOURS.contains(&hours) || hours > self.shown {
            return self;
        }
        Self {
            gray: hours,
            ..self
        }
    }
}

/// 設定の全部。既定は、覚えた値が無い時の物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// 現況で、返事待ちが増えた時に鳴らす。
    pub sound: bool,
    pub volume: Volume,
    /// 1 度に鳴らす回数。
    pub repeat: Repeat,
    /// 鳴らす時: 返事待ちの確認のページが増えた時。
    pub ring_pages: bool,
    /// 鳴らす時: 手の操作の頼みが増えた時。
    pub ring_hands: bool,
    pub brightness: Brightness,
    pub motion: Motion,
    pub crown: Crown,
    /// 現況の片付いた仕事の粒の明るさ。
    pub motes: Motes,
    /// 現況の GitHub の台座の長さ。
    pub plinth: Plinth,
    /// 現況の図の、置き場ごとのルール（何の項目で変えるか）。
    pub rules: Rules,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            volume: Volume::Middle,
            // 前の版と同じ 1 回。
            repeat: Repeat::Once,
            ring_pages: true,
            ring_hands: true,
            brightness: Brightness::System,
            motion: Motion::System,
            crown: Crown::default(),
            motes: Motes::default(),
            plinth: Plinth::default(),
            rules: Rules::STANDARD,
        }
    }
}

impl Settings {
    /// 覚えた名と値を 1 つ読む（[`SOUND`] と [`SETTINGS`]）。知らない名は、何もしない。
    pub fn restore(&mut self, name: &str, value: &str) {
        match name {
            SOUND => self.sound = value != "off",
            SETTINGS => self.restore_stored(value),
            _ => {}
        }
    }

    fn restore_stored(&mut self, value: &str) {
        let fresh = Self {
            sound: self.sound,
            ..Self::default()
        };
        *self = fresh;
        let Ok(Value::Object(stored)) = serde_json::from_str::<Value>(value) else {
            return;
        };
        let text = |name: &str| stored.get(name).and_then(Value::as_str);
        let pick =
            |name: &str, ids: &[&str]| text(name).and_then(|v| ids.iter().position(|id| *id == v));
        if let Some(n) = pick("volume", &Volume::ALL.map(Volume::id)) {
            self.volume = Volume::ALL[n];
        }
        if let Some(n) = pick("brightness", &Brightness::ALL.map(Brightness::id)) {
            self.brightness = Brightness::ALL[n];
        }
        if let Some(n) = pick("motion", &Motion::ALL.map(Motion::id)) {
            self.motion = Motion::ALL[n];
        }
        if let Some(n) = pick("crown", &Crown::ALL.map(Crown::id)) {
            self.crown = Crown::ALL[n];
        }
        if let Some(n) = pick("motes", &Motes::ALL.map(Motes::id)) {
            self.motes = Motes::ALL[n];
        }
        // 並べる長さを先に読み、灰にする長さはその内の時だけ読む（越えていれば、並べる長さに下げる）。
        let hours = |name: &str| stored.get(name).and_then(Value::as_i64);
        if let Some(shown) = hours("plinthHours") {
            self.plinth = self.plinth.with_shown(shown);
        }
        if let Some(gray) = hours("plinthGrayHours") {
            let shown = self.plinth.shown();
            self.plinth = self.plinth.with_gray(gray.min(shown));
        }
        // 置き場ごとに読む。知らない置き場・置けない項目は、その置き場だけ既定。
        if let Some(Value::Object(rules)) = stored.get("rules") {
            for (slot, item) in rules {
                if let Some(item) = item.as_str() {
                    self.rules = self.rules.named(slot, item);
                }
            }
        }
        if let Some(repeat) = stored
            .get("repeat")
            .and_then(Value::as_u64)
            .and_then(Repeat::of)
        {
            self.repeat = repeat;
        }
        let flag = |name: &str| stored.get(name).and_then(Value::as_bool);
        if let Some(on) = flag("ringPages") {
            self.ring_pages = on;
        }
        if let Some(on) = flag("ringHands") {
            self.ring_hands = on;
        }
    }

    /// 覚える名と値（替わった物だけでなく、みな）。
    pub fn saves(&self) -> [(&'static str, String); 2] {
        let mut stored = Map::new();
        stored.insert("volume".to_owned(), json!(self.volume.id()));
        stored.insert("repeat".to_owned(), json!(self.repeat.times()));
        stored.insert("ringPages".to_owned(), json!(self.ring_pages));
        stored.insert("ringHands".to_owned(), json!(self.ring_hands));
        stored.insert("brightness".to_owned(), json!(self.brightness.id()));
        stored.insert("motion".to_owned(), json!(self.motion.id()));
        stored.insert("crown".to_owned(), json!(self.crown.id()));
        stored.insert("motes".to_owned(), json!(self.motes.id()));
        stored.insert("plinthHours".to_owned(), json!(self.plinth.shown()));
        stored.insert("plinthGrayHours".to_owned(), json!(self.plinth.gray()));
        let rules = Slot::ALL.map(|slot| (slot.id().to_owned(), json!(self.rules.get(slot).id())));
        stored.insert(
            "rules".to_owned(),
            Value::Object(rules.into_iter().collect()),
        );
        let sound = if self.sound { "on" } else { "off" };
        [
            (SOUND, sound.to_owned()),
            (SETTINGS, Value::Object(stored).to_string()),
        ]
    }

    /// 鳴らし方。
    pub fn tone(&self) -> Tone {
        Tone {
            volume: self.volume,
            repeat: self.repeat,
        }
    }

    /// 新しく増えた待ちの名（[`crate::sound::Bell::heard`]）のうち、鳴らす物。
    pub fn rings(&self, names: Vec<String>) -> Vec<String> {
        let kept = |name: &String| {
            if name.starts_with("page ") {
                self.ring_pages
            } else if name.starts_with("hand ") {
                self.ring_hands
            } else {
                true
            }
        };
        names.into_iter().filter(kept).collect()
    }

    /// 動きを減らすか（`system` は、OS の「動きを減らす」）。
    pub fn calm(&self, system: bool) -> bool {
        match self.motion {
            Motion::System => system,
            Motion::Calm => true,
            Motion::Moving => false,
        }
    }

    /// egui に渡す明暗。
    pub fn theme(&self) -> ThemePreference {
        match self.brightness {
            Brightness::System => ThemePreference::System,
            Brightness::Dark => ThemePreference::Dark,
            Brightness::Light => ThemePreference::Light,
        }
    }
}

/// [`LANG`] の値（ほかの tab が選んだ言語）。
pub fn lang_of(value: &str) -> Option<Lang> {
    Lang::parse(value)
}
