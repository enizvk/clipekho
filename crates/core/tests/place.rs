use clipekho_core::place::{Rect, between, cards_width, panel_size, place, remember_size, resize};
use clipekho_core::settings::{OpenAt, Settings, Style};

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 25.0,
    w: 1440.0,
    h: 800.0,
};
fn at(o: OpenAt, cursor: (f64, f64), last: Option<(f64, f64)>) -> (f64, f64) {
    place(o, SCREEN, (520.0, 440.0), cursor, last)
}

#[test]
fn fixed_places_are_centered() {
    assert_eq!(at(OpenAt::Bottom, (0., 0.), None), (460.0, 373.0));
    assert_eq!(at(OpenAt::Top, (0., 0.), None), (460.0, 37.0));
    assert_eq!(at(OpenAt::Center, (0., 0.), None), (460.0, 205.0));
}

#[test]
fn near_cursor_is_offset_and_stays_on_screen() {
    assert_eq!(at(OpenAt::Cursor, (100., 100.), None), (108.0, 108.0));
    assert_eq!(at(OpenAt::Cursor, (1439., 820.), None), (908.0, 373.0));
}

#[test]
fn last_position_falls_back_to_the_center_and_is_pulled_into_view() {
    assert_eq!(at(OpenAt::Last, (0., 0.), None), (460.0, 205.0));
    assert_eq!(at(OpenAt::Last, (0., 0.), Some((200., 90.))), (200.0, 90.0));
    assert_eq!(at(OpenAt::Last, (0., 0.), Some((-3000., 90.))), (12.0, 90.0));
}

#[test]
fn a_panel_wider_than_the_screen_starts_at_the_margin() {
    assert_eq!(place(OpenAt::Bottom, SCREEN, (2000., 100.), (0., 0.), None).0, 12.0);
}

#[test]
fn cards_keep_the_users_width_but_fit_the_screen() {
    assert_eq!(cards_width(None, 1.0, 1800.0), 960.0);
    assert_eq!(cards_width(Some(1300.0), 1.0, 1800.0), 1300.0);
    assert_eq!(cards_width(Some(1300.0), 1.0, 1000.0), 976.0);
    assert_eq!(cards_width(Some(100.0), 1.0, 1800.0), 560.0);
}

#[test]
fn a_bigger_interface_makes_cards_wider_unless_the_user_chose_a_width() {
    assert_eq!(cards_width(None, 1.25, 1800.0), 1200.0);
    assert_eq!(cards_width(Some(1300.0), 1.25, 1800.0), 1300.0);
    assert_eq!(cards_width(Some(600.0), 1.25, 1800.0), 700.0);
}

#[test]
fn each_layout_remembers_its_own_size() {
    let mut s = Settings::default();
    assert_eq!(panel_size(&s, SCREEN), (520.0, 442.0));
    remember_size(&mut s, (600.0, 600.0));
    assert_eq!(panel_size(&s, SCREEN), (600.0, 600.0));
    s.preview = true;
    assert_eq!(panel_size(&s, SCREEN), (780.0, 600.0));
    s.style = Style::Cards;
    assert_eq!(panel_size(&s, SCREEN), (960.0, 252.0));
    remember_size(&mut s, (1100.0, 252.0));
    assert_eq!(panel_size(&s, SCREEN), (1100.0, 252.0));
    s.dense = true;
    assert_eq!(panel_size(&s, SCREEN), (1100.0, 164.0));
    (s.style, s.preview) = (Style::List, false);
    assert_eq!(panel_size(&s, SCREEN), (600.0, 600.0));
}

#[test]
fn a_remembered_size_still_fits_a_small_screen() {
    let mut s = Settings::default();
    remember_size(&mut s, (3000.0, 3000.0));
    assert_eq!(panel_size(&s, SCREEN), (1416.0, 776.0));
}

const PANEL: Rect = Rect {
    x: 400.0,
    y: 200.0,
    w: 520.0,
    h: 442.0,
};
fn drag(edge: &str, d: (f64, f64)) -> (f64, f64, f64, f64) {
    let r = resize(PANEL, edge, d, (400.0, 260.0), SCREEN);
    (r.x, r.y, r.w, r.h)
}

#[test]
fn dragging_a_side_keeps_the_opposite_side_in_place() {
    assert_eq!(drag("e", (80., 50.)), (400., 200., 600., 442.));
    assert_eq!(drag("w", (-80., 50.)), (320., 200., 600., 442.));
    assert_eq!(drag("s", (80., 50.)), (400., 200., 520., 492.));
    assert_eq!(drag("n", (80., -50.)), (400., 150., 520., 492.));
    assert_eq!(drag("nw", (-10., -20.)), (390., 180., 530., 462.));
}

#[test]
fn resizing_stops_at_the_smallest_size_and_the_screen_edge() {
    assert_eq!(drag("w", (500., 0.)), (520., 200., 400., 442.));
    assert_eq!(drag("e", (5000., 0.)), (400., 200., 1040., 442.));
    assert_eq!(drag("n", (0., -900.)), (400., 25., 520., 617.));
}

#[test]
fn a_glide_starts_and_ends_exactly_and_slows_down() {
    let to = Rect {
        x: 270.0,
        y: 200.0,
        w: 780.0,
        h: 442.0,
    };
    let at = |t| {
        let r = between(PANEL, to, t);
        (r.x, r.y, r.w, r.h)
    };
    assert_eq!(at(0.0), (400., 200., 520., 442.));
    assert_eq!(at(1.0), (270., 200., 780., 442.));
    assert_eq!(at(9.0), at(1.0), "a late frame must not overshoot");
    assert!(at(0.5).2 > 650.0, "more than half way at half time");
    // Both sides move together, so the middle stays put
    assert!((at(0.3).0 + at(0.3).2 / 2.0 - 660.0).abs() < 0.001);
}
