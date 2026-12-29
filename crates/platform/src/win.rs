use std::ffi::c_void;
use std::ptr;
use std::thread::sleep;
use std::time::Duration;

use windows::Graphics::Imaging::BitmapDecoder;
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmGetColorizationColor;
use windows::Win32::Graphics::Gdi::{DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW};
use windows::Win32::Security::Credentials::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{
    ASSOC_FILTER_RECOMMENDED, ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, DROPFILES, DragQueryFileW, HDROP,
    SHAssocEnumHandlers,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, PWSTR};

use crate::{App, AppFile, Content, Info, html};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn format(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(PCWSTR(wide(name).as_ptr())) }
}

/// Closes the clipboard on drop, or every other app would be locked out.
struct Open;
impl Open {
    fn new() -> Option<Self> {
        // Another app may hold it for a moment
        for _ in 0..10 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            sleep(Duration::from_millis(10));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn bytes(f: u32) -> Option<Vec<u8>> {
    unsafe {
        let mem = HGLOBAL(GetClipboardData(f).ok()?.0);
        let p = GlobalLock(mem) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, GlobalSize(mem)).to_vec();
        let _ = GlobalUnlock(mem);
        Some(v)
    }
}

fn put(f: u32, b: &[u8]) {
    unsafe {
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, b.len().max(1)) else {
            return;
        };
        let p = GlobalLock(mem) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(mem));
            return;
        }
        ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(mem);
        // The system owns the memory after this, unless it failed
        if SetClipboardData(f, Some(HANDLE(mem.0))).is_err() {
            let _ = GlobalFree(Some(mem));
        }
    }
}

fn until_nul(b: Vec<u8>) -> String {
    String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).into_owned()
}

pub struct Board;

impl Board {
    pub fn system() -> Self {
        Self
    }
    pub fn changes(&self) -> i64 {
        unsafe { GetClipboardSequenceNumber() }.into()
    }

    /// None while another app holds the clipboard. A private copy must not look like a normal one then.
    pub fn info(&self) -> Option<Info> {
        let _open = Open::new()?;
        let (mut formats, mut f) = (vec![], 0);
        loop {
            f = unsafe { EnumClipboardFormats(f) };
            if f == 0 {
                break;
            }
            let mut name = [0u16; 256];
            let n = unsafe { GetClipboardFormatNameW(f, &mut name) };
            formats.push(if n > 0 {
                String::from_utf16_lossy(&name[..n as usize])
            } else {
                f.to_string()
            });
        }
        let has = |t: &str| formats.iter().any(|x| x == t);
        let denied = has("CanIncludeInClipboardHistory")
            && bytes(format("CanIncludeInClipboardHistory")).is_some_and(|b| b.iter().all(|x| *x == 0));
        Some(Info {
            concealed: denied || has("ExcludeClipboardContentFromMonitorProcessing"),
            transient: has("Clipboard Viewer Ignore"),
            remote: false,
            formats,
        })
    }

    pub fn read(&self) -> Option<Content> {
        let _open = Open::new()?;
        let files = files();
        if !files.is_empty() {
            return Some(Content {
                files,
                ..Default::default()
            });
        }
        let text = bytes(CF_UNICODETEXT.0.into())
            .map(|b| {
                let w: Vec<u16> = b
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|c| *c != 0)
                    .collect();
                String::from_utf16_lossy(&w)
            })
            .filter(|t| !t.is_empty());
        if text.is_some() {
            let html = bytes(format("HTML Format")).and_then(|b| html::unwrap(&until_nul(b)));
            return Some(Content {
                text,
                html,
                rtf: bytes(format("Rich Text Format")),
                ..Default::default()
            });
        }
        Some(Content {
            image: bytes(format("PNG")).or_else(|| bytes(CF_DIB.0.into()).and_then(dib_to_bmp)),
            ..Default::default()
        })
    }

    pub fn write(&self, c: &Content) -> i64 {
        if let Some(_open) = Open::new() {
            let _ = unsafe { EmptyClipboard() };
            if let Some(t) = &c.text {
                put(
                    CF_UNICODETEXT.0.into(),
                    &wide(t).iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<_>>(),
                );
            }
            if let Some(h) = &c.html {
                put(format("HTML Format"), html::wrap(h).as_bytes());
            }
            if let Some(r) = &c.rtf {
                put(format("Rich Text Format"), r);
            }
            if let Some(i) = &c.image {
                put(format("PNG"), i);
            }
            // A DIB is a BMP without its 14 byte file header
            if let Some(b) = c.bmp.as_ref().and_then(|b| b.get(14..)) {
                put(CF_DIB.0.into(), b);
            }
            if !c.files.is_empty() {
                put(CF_HDROP.0.into(), &drop_files(&c.files));
            }
            if c.private {
                put(format("ExcludeClipboardContentFromMonitorProcessing"), &[0]);
                put(format("CanIncludeInClipboardHistory"), &[0; 4]);
                put(format("CanUploadToCloudClipboard"), &[0; 4]);
            }
        }
        self.changes()
    }

    pub fn clear(&self) -> i64 {
        if let Some(_open) = Open::new() {
            let _ = unsafe { EmptyClipboard() };
        }
        self.changes()
    }
}

fn files() -> Vec<String> {
    unsafe {
        let Ok(h) = GetClipboardData(CF_HDROP.0.into()) else {
            return vec![];
        };
        let h = HDROP(h.0);
        (0..DragQueryFileW(h, u32::MAX, None))
            .map(|i| {
                let mut buf = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                let n = DragQueryFileW(h, i, Some(&mut buf)) as usize;
                String::from_utf16_lossy(&buf[..n])
            })
            .collect()
    }
}

fn drop_files(files: &[String]) -> Vec<u8> {
    let head = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32,
        fWide: BOOL(1),
        ..Default::default()
    };
    let mut out =
        unsafe { std::slice::from_raw_parts(ptr::from_ref(&head).cast::<u8>(), size_of::<DROPFILES>()) }.to_vec();
    for f in files {
        out.extend(wide(f).iter().flat_map(|w| w.to_le_bytes()));
    }
    out.extend([0, 0]);
    out
}

fn dib_to_bmp(dib: Vec<u8>) -> Option<Vec<u8>> {
    let int = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (size, bits, compression, used) = (
        int(0)?,
        u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?),
        int(16)?,
        int(32)?,
    );
    const BITFIELDS: u32 = 3;
    let masks = if compression == BITFIELDS && size == 40 { 12 } else { 0 };
    let colors = if used > 0 {
        used
    } else if bits <= 8 {
        1 << bits
    } else {
        0
    };
    let pixels = colors.checked_mul(4)?.checked_add(14 + size + masks)?;
    let mut out = b"BM".to_vec();
    out.extend((dib.len() as u32 + 14).to_le_bytes());
    out.extend([0; 4]);
    out.extend(pixels.to_le_bytes());
    out.extend(dib);
    Some(out)
}

fn describe(w: HWND) -> Option<App> {
    let mut pid = 0;
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    unsafe {
        GetWindowThreadProcessId(w, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
    }
    let path = String::from_utf16_lossy(&buf[..n as usize]);
    let exe = path.rsplit('\\').next()?;
    let name = exe.strip_suffix(".exe").unwrap_or(exe);
    Some(App {
        id: exe.to_lowercase(),
        name: name.into(),
        target: w.0 as isize,
    })
}

pub fn front_app() -> Option<App> {
    describe(unsafe { GetForegroundWindow() })
}

/// 10 for Windows 10 and 11, and the build number that tells them apart
pub fn version() -> (u64, u64) {
    let v = windows_version::OsVersion::current();
    (v.major.into(), v.build.into())
}

/// Installed font families. The ones with an @ are for vertical text.
pub fn fonts() -> Vec<String> {
    unsafe extern "system" fn each(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, out: LPARAM) -> i32 {
        let name = unsafe { &(*font).lfFaceName };
        let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        unsafe {
            (*(out.0 as *mut Vec<String>)).push(String::from_utf16_lossy(&name[..end]));
        }
        1
    }
    let mut all: Vec<String> = Vec::new();
    unsafe {
        let screen = GetDC(None);
        let any = LOGFONTW {
            lfCharSet: DEFAULT_CHARSET,
            ..Default::default()
        };
        EnumFontFamiliesExW(screen, &any, Some(each), LPARAM(&mut all as *mut _ as isize), 0);
        ReleaseDC(None, screen);
    }
    all.retain(|f| !f.starts_with('@'));
    all.sort_by_key(|f| f.to_lowercase());
    all.dedup();
    all
}

pub fn running_apps() -> Vec<App> {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(w).as_bool() && GetWindowTextLengthW(w) > 0 {
                (*(out.0 as *mut Vec<App>)).extend(describe(w));
            }
        }
        BOOL(1)
    }
    let mut all: Vec<App> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut all as isize)) };
    all.sort_by_key(|a| a.name.to_lowercase());
    all.dedup_by(|a, b| a.id == b.id);
    all
}

/// Reads the text in a picture, on this computer only. None means text can't be read here at all.
pub fn read_text(image: &[u8]) -> Option<String> {
    // Fails harmlessly when this thread is already set up
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    // Missing when none of the user's languages has text recognition installed
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let read = || -> windows::core::Result<String> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(image)?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        stream.Seek(0)?;
        let picture = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let max = OcrEngine::MaxImageDimension()?;
        if picture.PixelWidth()? > max || picture.PixelHeight()? > max {
            return Ok(String::new());
        }
        let result = engine
            .RecognizeAsync(&picture.GetSoftwareBitmapAsync()?.join()?)?
            .join()?;
        let lines: Vec<String> = result
            .Lines()?
            .into_iter()
            .filter_map(|l| l.Text().ok())
            .map(|t| t.to_string_lossy())
            .collect();
        Ok(lines.join("\n"))
    };
    Some(read().unwrap_or_default())
}

/// Windows owns the text until it is freed
unsafe fn taken(p: PWSTR) -> Option<String> {
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
    s
}

/// The default app for a file, and every app Windows suggests for it, as (path, name)
pub fn openers(file: &str) -> (Option<AppFile>, Vec<AppFile>) {
    let Some(ext) = std::path::Path::new(file).extension() else {
        return (None, vec![]);
    };
    let ext = wide(&format!(".{}", ext.to_string_lossy()));
    let ext = PCWSTR(ext.as_ptr());
    let mut all: Vec<AppFile> = vec![];
    let mut exe = [0u16; 1024];
    let mut len = exe.len() as u32;
    unsafe {
        if let Ok(list) = SHAssocEnumHandlers(ext, ASSOC_FILTER_RECOMMENDED) {
            loop {
                let mut one = [None];
                if list.Next(&mut one, None).is_err() {
                    break;
                }
                let [Some(h)] = one else { break };
                let (Some(path), Some(name)) = (
                    h.GetName().ok().and_then(|p| taken(p)),
                    h.GetUIName().ok().and_then(|p| taken(p)),
                ) else {
                    continue;
                };
                // Store apps and old viewers have no program file to start
                if path.to_lowercase().ends_with(".exe") && std::path::Path::new(&path).is_file() {
                    all.push((path, name));
                }
            }
        }
        let _ = AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            ext,
            PCWSTR::null(),
            Some(PWSTR(exe.as_mut_ptr())),
            &mut len,
        );
    }
    let exe = String::from_utf16_lossy(exe.split(|c| *c == 0).next().unwrap_or_default());
    let default = all
        .iter()
        .position(|(p, _)| p.eq_ignore_ascii_case(&exe))
        .map(|i| all.remove(i));
    (default, all)
}

pub fn open_with(app: &str, files: &[String]) -> Result<(), String> {
    std::process::Command::new(app)
        .args(files)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

pub fn activate(app: &App) -> bool {
    unsafe { SetForegroundWindow(HWND(app.target as *mut c_void)) }.as_bool()
}

/// Not done yet on Windows. The UI shows a letter instead.
pub fn app_icon(_id: &str) -> Option<Vec<u8>> {
    None
}

/// Position and size in one step, or the window would shake while it glides. Real pixels.
pub fn set_frame(window: *mut c_void, x: f64, y: f64, w: f64, h: f64) {
    let _ = unsafe {
        SetWindowPos(
            HWND(window),
            None,
            x.round() as i32,
            y.round() as i32,
            w.round() as i32,
            h.round() as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

pub fn less_transparency() -> bool {
    false
}

/// Windows has no call that tells this
pub fn screen_shared() -> bool {
    false
}

pub fn less_motion() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(ptr::from_mut(&mut on).cast()),
            Default::default(),
        )
    };
    !on.as_bool()
}

pub fn accent() -> Option<String> {
    let (mut argb, mut opaque) = (0, BOOL(0));
    unsafe { DwmGetColorizationColor(&mut argb, &mut opaque) }.ok()?;
    Some(format!("#{:06x}", argb & 0x00ff_ffff))
}

pub fn can_paste(_ask: bool) -> bool {
    true
}

/// Presses Ctrl+V in the app in front.
pub fn press_paste() -> bool {
    let key = |k: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: k,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let up = KEYEVENTF_KEYUP;
    let down = KEYBD_EVENT_FLAGS(0);
    // Shift may still be held from the shortcut, and Ctrl+Shift+V is another command
    let keys = [
        key(VK_SHIFT, up),
        key(VK_MENU, up),
        key(VK_CONTROL, down),
        key(VK_V, down),
        key(VK_V, up),
        key(VK_CONTROL, up),
    ];
    unsafe { SendInput(&keys, size_of::<INPUT>() as i32) as usize == keys.len() }
}

pub fn load_key(service: &str) -> Result<Option<Vec<u8>>, String> {
    let name = wide(service);
    let mut c = ptr::null_mut();
    unsafe {
        match CredReadW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None, &mut c) {
            Ok(()) => {
                let (blob, len) = ((*c).CredentialBlob, (*c).CredentialBlobSize as usize);
                // An empty one is reported as damaged, never replaced
                let key = if blob.is_null() {
                    vec![]
                } else {
                    std::slice::from_raw_parts(blob, len).to_vec()
                };
                CredFree(c.cast());
                Ok(Some(key))
            }
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(e) => Err(e.message()),
        }
    }
}

pub fn save_key(service: &str, key: &[u8]) -> Result<(), String> {
    let (mut name, mut user, mut blob) = (wide(service), wide("master-key"), key.to_vec());
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlob: blob.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0) }.map_err(|e| e.message())
}
