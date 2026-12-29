//! Clipboard, source app, paste keystroke and key storage. One module per OS, same functions in each.
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(any(windows, test))]
mod html;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

/// Path and name of an installed app
pub type AppFile = (String, String);

pub fn app_file(path: &str) -> Option<AppFile> {
    Some((
        path.into(),
        std::path::Path::new(path).file_stem()?.to_string_lossy().into_owned(),
    ))
}

/// What the clipboard says about itself, without its content.
#[derive(Debug, Clone, Default)]
pub struct Info {
    pub formats: Vec<String>,
    /// Marked as private, usually by a password manager
    pub concealed: bool,
    pub transient: bool,
    /// Came from another Apple device
    pub remote: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub text: Option<String>,
    pub html: Option<String>,
    pub rtf: Option<Vec<u8>>,
    /// PNG, TIFF or BMP
    pub image: Option<Vec<u8>>,
    /// Same picture as BMP. Many Windows apps can't paste PNG.
    pub bmp: Option<Vec<u8>>,
    pub files: Vec<String>,
    /// Tells other clipboard managers to skip it
    pub private: bool,
    /// The page a browser says the text came from
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    /// Bundle ID on macOS, lowercase exe name on Windows
    pub id: String,
    pub name: String,
    /// Process ID on macOS, window handle on Windows
    pub target: isize,
}
