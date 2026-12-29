use crate::settings::{OpenAt, Settings, Style};

pub const MARGIN: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

const CARDS: f64 = 960.0;
const CARDS_MIN: f64 = 560.0;

/// Width of the card panel. A small screen narrows it without forgetting the user's choice.
pub fn cards_width(wanted: Option<f64>, zoom: f64, screen: f64) -> f64 {
    wanted
        .unwrap_or(CARDS * zoom)
        .max(CARDS_MIN * zoom)
        .min(screen - 2.0 * MARGIN)
}

/// Smallest usable size of the current layout
pub fn min_size(s: &Settings) -> (f64, f64) {
    let (w, h) = match (s.style, s.preview) {
        (Style::Cards, _) => (CARDS_MIN, card_height(s)),
        (_, true) => (560.0, 260.0),
        _ => (400.0, 260.0),
    };
    (w * s.zoom(), h * s.zoom())
}

/// Same numbers as shelf.css
fn card_height(s: &Settings) -> f64 {
    if s.dense { 164.0 } else { 252.0 }
}

/// The user's size for this layout, or the default. Never bigger than the screen.
pub fn panel_size(s: &Settings, screen: Rect) -> (f64, f64) {
    let (zoom, min) = (s.zoom(), min_size(s));
    let (w, h) = match s.style {
        Style::Cards => (cards_width(s.cards_width, zoom, screen.w), card_height(s) * zoom),
        Style::List => {
            let w = if s.preview {
                s.preview_width.unwrap_or(780.0 * zoom)
            } else {
                s.list_width.unwrap_or(520.0 * zoom)
            };
            (w.max(min.0), s.list_height.unwrap_or(442.0 * zoom).max(min.1))
        }
    };
    (w.min(screen.w - 2.0 * MARGIN), h.min(screen.h - 2.0 * MARGIN))
}

pub fn remember_size(s: &mut Settings, (w, h): (f64, f64)) {
    match (s.style, s.preview) {
        (Style::Cards, _) => {
            s.cards_width = Some(w);
            return;
        }
        (_, true) => s.preview_width = Some(w),
        _ => s.list_width = Some(w),
    }
    s.list_height = Some(h);
}

/// One moment of a glide, slowing down towards the end. `t` runs from 0 to 1.
pub fn between(a: Rect, b: Rect, t: f64) -> Rect {
    if t >= 1.0 {
        return b;
    }
    let k = 1.0 - (1.0 - t.max(0.0)).powi(3);
    let mix = |a: f64, b: f64| a + (b - a) * k;
    Rect {
        x: mix(a.x, b.x),
        y: mix(a.y, b.y),
        w: mix(a.w, b.w),
        h: mix(a.h, b.h),
    }
}

/// Moves one side or corner ("e", "nw"). The opposite side stays where it is.
pub fn resize(r: Rect, edge: &str, (dx, dy): (f64, f64), min: (f64, f64), screen: Rect) -> Rect {
    let has = |c| edge.contains(c);
    let grow = |size: f64, by: f64, min: f64, room: f64| (size + by).min(room).max(min);
    let mut n = r;
    if has('e') {
        n.w = grow(r.w, dx, min.0, screen.x + screen.w - r.x);
    }
    if has('w') {
        n.w = grow(r.w, -dx, min.0, r.x + r.w - screen.x);
        n.x = r.x + r.w - n.w;
    }
    if has('s') {
        n.h = grow(r.h, dy, min.1, screen.y + screen.h - r.y);
    }
    if has('n') {
        n.h = grow(r.h, -dy, min.1, r.y + r.h - screen.y);
        n.y = r.y + r.h - n.h;
    }
    n
}

/// Top left corner of the panel. `screen` is the part not covered by the menu bar, Dock or taskbar.
pub fn place(
    open_at: OpenAt,
    screen: Rect,
    (w, h): (f64, f64),
    cursor: (f64, f64),
    last: Option<(f64, f64)>,
) -> (f64, f64) {
    let middle = screen.x + (screen.w - w) / 2.0;
    let bottom = (middle, screen.y + screen.h - h - MARGIN);
    let center = (middle, screen.y + (screen.h - h) / 2.0);
    let (x, y) = match open_at {
        OpenAt::Bottom => bottom,
        OpenAt::Top => (middle, screen.y + MARGIN),
        OpenAt::Center => center,
        OpenAt::Cursor => (cursor.0 + 8.0, cursor.1 + 8.0),
        OpenAt::Last => last.unwrap_or(center),
    };
    let fit = |v: f64, start: f64, room: f64, size: f64| v.min(start + room - size - MARGIN).max(start + MARGIN);
    (fit(x, screen.x, screen.w, w), fit(y, screen.y, screen.h, h))
}
