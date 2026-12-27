use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::Exclusions;
use crate::{Error, Result};

macro_rules! choice {
    ($name:ident { $first:ident $(, $rest:ident)* }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { #[default] $first $(, $rest)* }
    };
}
choice!(Style { List, Cards });
choice!(OpenAt { Center, Last, Cursor, Top, Bottom });
choice!(PinsAt { Top, Bottom });
choice!(Theme { System, Light, Dark });
choice!(OnOpen { New, Always, Keep });
choice!(PasteAs { Original, Plain });
choice!(Secrets { Minutes, Hour, Never });
choice!(Updates { Off, Ask, Auto });
choice!(Unit { Days, Hours, Weeks, Months });
choice!(Hold { Mod, Alt, Shift });

const SCALES: [u32; 7] = [80, 90, 100, 110, 125, 150, 175];
const FONT_SIZES: std::ops::RangeInclusive<u32> = 11..=20;
const HOUR: i64 = 3_600_000;
const MAX_CLIPS: u32 = 100_000;

/// Older versions saved "unlimited" as nothing
fn capped<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<u32, D::Error> {
    Ok(Option::<u32>::deserialize(d)?.unwrap_or(MAX_CLIPS))
}

impl Secrets {
    pub fn lifetime(self) -> Option<i64> {
        match self { Self::Minutes => Some(HOUR / 6), Self::Hour => Some(HOUR), Self::Never => None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period { pub n: u32, pub unit: Unit }
impl Period {
    pub fn ms(self) -> i64 {
        let hours = match self.unit { Unit::Hours => 1, Unit::Days => 24, Unit::Weeks => 24 * 7, Unit::Months => 24 * 30 };
        i64::from(self.n) * hours * HOUR
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub style: Style,
    pub dense: bool,
    pub preview: bool,
    pub open_at: OpenAt,
    /// Remembered spot for each style
    pub last_list: Option<(f64, f64)>,
    pub last_cards: Option<(f64, f64)>,
    /// The width the user dragged the card panel to
    pub cards_width: Option<f64>,
    /// The size the user dragged the list panel to. The preview needs a width of its own.
    pub list_width: Option<f64>,
    pub preview_width: Option<f64>,
    pub list_height: Option<f64>,
    /// Show the source app of each clip
    pub app_icons: bool,
    /// Show file type icons and thumbnails
    pub file_icons: bool,
    pub pins_at: PinsAt,
    pub pin_line: bool,
    pub theme: Theme,
    /// Interface size in percent
    pub scale: u32,
    /// Text in the panel, in pixels before the interface size
    pub font_size: u32,
    pub on_top: bool,
    pub on_open: OnOpen,
    /// Paste into the app in front. When off, the clip is only copied.
    pub direct: bool,
    pub paste_as: PasteAs,
    /// Milliseconds between clipboard checks
    pub interval: u64,
    pub login: bool,
    pub tray: bool,
    pub paused: bool,
    /// Action to key combo. An empty combo means not set.
    pub keys: BTreeMap<String, String>,
    pub quick_key: Hold,
    pub format_key: Hold,
    /// None keeps clips forever
    pub keep: Option<Period>,
    /// None is unlimited
    #[serde(deserialize_with = "capped")]
    pub max: u32,
    pub secrets: Secrets,
    pub updates: Updates,
    pub exclusions: Exclusions,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::List, dense: false, preview: false,
            open_at: OpenAt::Last, last_list: None, last_cards: None, cards_width: None, list_width: None, preview_width: None, list_height: None,
            app_icons: true, file_icons: true,
            pins_at: PinsAt::Top, pin_line: true,
            theme: Theme::System, scale: 100, font_size: 15, on_top: false, on_open: OnOpen::New,
            direct: true, paste_as: PasteAs::Original, interval: 250,
            login: false, tray: true, paused: false,
            keys: [("open", "mod+shift+v"), ("reset", "mod+r")].map(|(a, k)| (a.into(), k.into())).into(),
            quick_key: Hold::Mod, format_key: Hold::Shift,
            keep: Some(Period { n: 90, unit: Unit::Days }), max: 5000,
            secrets: Secrets::Minutes, updates: Updates::Auto,
            exclusions: Exclusions::default(),
        }
    }
}

impl Settings {
    pub fn check(&self) -> Result<()> {
        if self.keep.is_some_and(|k| !(1..=999).contains(&k.n)) { return Err(Error::Invalid("Enter a whole number from 1 to 999.")); }
        if !(1..=MAX_CLIPS).contains(&self.max) { return Err(Error::Invalid("Enter a whole number from 1 to 100,000.")); }
        if ![250, 500, 1000, 2000].contains(&self.interval) { return Err(Error::Invalid("Choose one of the listed intervals.")); }
        if !FONT_SIZES.contains(&self.font_size) || !SCALES.contains(&self.scale) { return Err(Error::Invalid("Choose one of the listed sizes.")); }
        if self.quick_key == self.format_key { return Err(Error::Invalid("Quick paste and paste format need different keys.")); }
        Ok(())
    }

    pub fn zoom(&self) -> f64 { f64::from(self.scale) / 100.0 }

    /// Takes over what only this computer knows
    pub fn keep_places(&mut self, from: &Self) {
        (self.last_list, self.last_cards) = (from.last_list, from.last_cards);
        (self.cards_width, self.list_width, self.preview_width, self.list_height) = (from.cards_width, from.list_width, from.preview_width, from.list_height);
    }
}
