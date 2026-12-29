//! Shows in the menu bar whether other people can see Clipekho while the screen is shared.

use std::sync::atomic::Ordering::Relaxed;
use std::thread;
use std::time::Duration;

use clipekho_platform as os;
use tauri::AppHandle;

use crate::state::shared;
use crate::{log, menu};

/// What the menu bar icon says
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Normal,
    Hidden,
    Exposed,
}

pub fn look(shared: bool, hides: bool) -> Look {
    match (shared, hides) {
        (false, _) => Look::Normal,
        (true, true) => Look::Hidden,
        (true, false) => Look::Exposed,
    }
}

pub fn now(app: &AppHandle) -> Look {
    let s = shared(app);
    look(s.screen_shared.load(Relaxed), s.settings().hide_from_capture)
}

pub fn watch(app: &AppHandle) {
    loop {
        let on = os::screen_shared();
        if shared(app).screen_shared.swap(on, Relaxed) != on {
            log::note("screen_shared", &[("on", on.into())]);
            if now(app) == Look::Hidden && !os::less_motion() {
                for i in 1..12u8 {
                    menu::draw_tray(app, f32::from(i) / 12.0);
                    thread::sleep(Duration::from_millis(40));
                }
            }
            menu::refresh_tray(app);
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// Draws the line through the icon, from the top left. `part` goes from 0 to 1.
pub fn cross_out(rgba: &mut [u8], width: usize, part: f32) {
    const LINE: f32 = 1.8;
    const GAP: f32 = 4.2;
    let (from, size) = (5.0, width as f32);
    let to = from + (size - 2.0 * from) * part;
    for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % width) as f32, (i / width) as f32);
        let near = ((x + y) / 2.0).clamp(from, to);
        let away = (x - near).hypot(y - near);
        let cover = |half: f32| (half + 0.5 - away).clamp(0.0, 1.0);
        let kept = f32::from(p[3]) * (1.0 - cover(GAP));
        if cover(LINE) > 0.0 {
            p[..3].fill(0);
        }
        p[3] = kept.max(255.0 * cover(LINE)) as u8;
    }
}

pub fn redden(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        p[..3].copy_from_slice(&[226, 60, 55]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 44;
    fn alpha(p: &[u8], x: usize, y: usize) -> u8 {
        p[(y * W + x) * 4 + 3]
    }

    #[test]
    fn the_icon_warns_only_when_others_can_see_the_app() {
        assert_eq!(look(false, true), Look::Normal);
        assert_eq!(look(false, false), Look::Normal);
        assert_eq!(look(true, true), Look::Hidden);
        assert_eq!(look(true, false), Look::Exposed);
    }

    #[test]
    fn the_line_grows_across_the_icon() {
        let (mut half, mut full) = (vec![0; W * W * 4], vec![0; W * W * 4]);
        cross_out(&mut half, W, 0.5);
        cross_out(&mut full, W, 1.0);
        assert_eq!((alpha(&half, 12, 12), alpha(&half, 34, 34)), (255, 0));
        assert_eq!((alpha(&full, 12, 12), alpha(&full, 34, 34)), (255, 255));
        assert_eq!(alpha(&full, 34, 10), 0, "the rest stays as it was");
    }

    #[test]
    fn a_gap_keeps_the_line_apart_from_the_icon() {
        let mut p = vec![255; W * W * 4];
        cross_out(&mut p, W, 1.0);
        assert_eq!((alpha(&p, 22, 22), alpha(&p, 25, 20), alpha(&p, 34, 10)), (255, 0, 255));
    }

    #[test]
    fn the_warning_is_red_and_keeps_the_shape() {
        let mut p = vec![0, 0, 0, 255, 0, 0, 0, 0];
        redden(&mut p);
        assert!(p[0] > 200 && p[1] < 100 && p[2] < 100);
        assert_eq!((p[3], p[7]), (255, 0));
    }
}
