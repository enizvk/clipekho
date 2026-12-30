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
choice!(OpenAt {
    Center,
    Last,
    Cursor,
    Top,
    Bottom
});
choice!(PinsAt { Top, Bottom });
choice!(Theme { System, Light, Dark });
choice!(OnOpen { New, Always, Keep });
choice!(PasteAs { Original, Plain });
// Minutes is the 10 minute choice. The name stays so saved settings still load.
choice!(Secrets {
    Minutes,
    One,
    Two,
    Three,
    Five,
    Hour,
    Custom,
    Never
});
choice!(Updates { Off, Ask, Auto });
choice!(Action { Off, Mask, Skip });
choice!(Unit {
    Days,
    Hours,
    Weeks,
    Months
});
choice!(Hold { Mod, Alt, Shift });

const SCALES: [u32; 7] = [80, 90, 100, 110, 125, 150, 175];
const FONT_SIZES: std::ops::RangeInclusive<u32> = 11..=20;
const HOUR: i64 = 3_600_000;
const MAX_CLIPS: u32 = 100_000;

/// Older versions saved "unlimited" as nothing
fn capped<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<u32, D::Error> {
    Ok(Option::<u32>::deserialize(d)?.unwrap_or(MAX_CLIPS))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub n: u32,
    pub unit: Unit,
}
impl Period {
    pub fn ms(self) -> i64 {
        let hours = match self.unit {
            Unit::Hours => 1,
            Unit::Days => 24,
            Unit::Weeks => 24 * 7,
            Unit::Months => 24 * 30,
        };
        i64::from(self.n) * hours * HOUR
    }
}

/// An app that opens files
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opener {
    pub path: String,
    pub name: String,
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
    /// Show the source app name under each clip in the list
    pub app_names: bool,
    /// Show file type icons and thumbnails
    pub file_icons: bool,
    pub pins_at: PinsAt,
    pub pin_line: bool,
    pub theme: Theme,
    /// Interface size in percent
    pub scale: u32,
    /// Font family of the panel. Empty means the system font.
    pub font: String,
    /// Text in the panel, in pixels before the interface size
    pub font_size: u32,
    pub on_top: bool,
    pub on_open: OnOpen,
    /// Search forgives typos
    pub fuzzy: bool,
    /// Leaves the windows out of screenshots, recordings and shared screens
    pub hide_from_capture: bool,
    /// Lets a blurred desktop show through the panel
    pub frosted: bool,
    /// In percent, used when `frosted` is on
    pub opacity: u32,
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
    /// Used when `secrets` is custom
    pub secrets_minutes: u32,
    pub updates: Updates,
    /// Extra secret formats by id. Missing means off.
    pub formats: BTreeMap<String, Action>,
    pub exclusions: Exclusions,
    /// The app last used to open each file type
    pub open_with: BTreeMap<String, Opener>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::List,
            dense: false,
            preview: false,
            open_at: OpenAt::Last,
            last_list: None,
            last_cards: None,
            cards_width: None,
            list_width: None,
            preview_width: None,
            list_height: None,
            app_icons: true,
            app_names: false,
            file_icons: true,
            pins_at: PinsAt::Top,
            pin_line: true,
            theme: Theme::System,
            scale: 100,
            font: String::new(),
            font_size: 15,
            on_top: false,
            on_open: OnOpen::New,
            fuzzy: true,
            hide_from_capture: true,
            frosted: true,
            // Windows shows the desktop without blur, so it needs more cover to stay readable
            opacity: if cfg!(windows) { 80 } else { 50 },
            direct: true,
            paste_as: PasteAs::Original,
            interval: 250,
            login: false,
            tray: true,
            paused: false,
            keys: [("open", "mod+shift+v"), ("reset", "mod+r")]
                .map(|(a, k)| (a.into(), k.into()))
                .into(),
            quick_key: Hold::Mod,
            format_key: Hold::Shift,
            keep: Some(Period {
                n: 90,
                unit: Unit::Days,
            }),
            max: 5000,
            secrets: Secrets::Minutes,
            secrets_minutes: 10,
            updates: Updates::Auto,
            formats: BTreeMap::new(),
            exclusions: Exclusions::default(),
            open_with: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn check(&self) -> Result<()> {
        if self.keep.is_some_and(|k| !(1..=999).contains(&k.n)) {
            return Err(Error::Invalid("Enter a whole number from 1 to 999."));
        }
        if !(1..=MAX_CLIPS).contains(&self.max) {
            return Err(Error::Invalid("Enter a whole number from 1 to 100,000."));
        }
        if !(1..=1440).contains(&self.secrets_minutes) {
            return Err(Error::Invalid("Enter a whole number of minutes from 1 to 1,440."));
        }
        if ![250, 500, 1000, 2000].contains(&self.interval) {
            return Err(Error::Invalid("Choose one of the listed intervals."));
        }
        if !FONT_SIZES.contains(&self.font_size) || !SCALES.contains(&self.scale) {
            return Err(Error::Invalid("Choose one of the listed sizes."));
        }
        // It ends up in a style, so nothing that could end the name early
        if self.font.chars().count() > 100 || self.font.contains(|c: char| c.is_control() || c == '"' || c == '\\') {
            return Err(Error::Invalid("Choose one of the listed fonts."));
        }
        if !(30..=100).contains(&self.opacity) {
            return Err(Error::Invalid("Choose an opacity from 30 to 100%."));
        }
        if self.quick_key == self.format_key {
            return Err(Error::Invalid("Quick paste and paste format need different keys."));
        }
        Ok(())
    }

    /// How long a secret is kept. None means it is never saved.
    pub fn secret_lifetime(&self) -> Option<i64> {
        let minutes = match self.secrets {
            Secrets::One => 1,
            Secrets::Two => 2,
            Secrets::Three => 3,
            Secrets::Five => 5,
            Secrets::Minutes => 10,
            Secrets::Hour => 60,
            Secrets::Custom => self.secrets_minutes,
            Secrets::Never => return None,
        };
        Some(i64::from(minutes) * HOUR / 60)
    }

    /// These settings with some of them replaced
    pub fn with(&self, change: serde_json::Map<String, serde_json::Value>) -> Result<Self> {
        let mut all = serde_json::to_value(self).expect("settings are plain data");
        if let Some(o) = all.as_object_mut() {
            o.extend(change);
        }
        serde_json::from_value(all).map_err(|_| Error::Invalid("This setting has a value that isn't valid."))
    }

    pub fn zoom(&self) -> f64 {
        f64::from(self.scale) / 100.0
    }

    /// Takes over what only this computer knows
    pub fn keep_places(&mut self, from: &Self) {
        (self.last_list, self.last_cards) = (from.last_list, from.last_cards);
        (self.cards_width, self.list_width, self.preview_width, self.list_height) =
            (from.cards_width, from.list_width, from.preview_width, from.list_height);
        // A settings file must never decide which app gets started
        self.open_with = from.open_with.clone();
    }
}
