//! The sidebar: its footprint in the frame, the side it sits on, the names timer and the
//! toggle key.

use egui::{pos2, vec2, Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::config::SidebarSide;
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::icons::Icon;
use trybit_terminal::ui::layout::{grid_for, sidebar_offset, sidebar_width};
use trybit_terminal::ui::sidebar::{self, Row, Sidebar, RAIL};

const TILE_TEXT: f32 = 10.0 + 19.0;

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))
}

/// Runs one frame with explicit events and time, and answers the words the frame drew
/// with their text position, and what the rail asked for.
fn run_frame(
    ctx: &Context,
    sidebar: &mut Sidebar,
    rows: &[Row<'_>],
    time: Option<f64>,
    events: Vec<Event>,
) -> (Vec<(String, Pos2)>, Option<sidebar::Event>) {
    let input = RawInput {
        screen_rect: Some(screen()),
        events,
        time,
        ..Default::default()
    };
    let mut event = None;
    let output = ctx.run(input, |ctx| {
        event = sidebar.show(ctx, &Theme::default(), rows, false);
    });
    let words = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => Some((text.galley.text().to_string(), text.pos)),
            _ => None,
        })
        .collect();
    (words, event)
}

/// Runs one frame of the rail with the pointer at `at`, and answers the words the frame
/// drew, with the room each one had to draw in.
fn frame(
    ctx: &Context,
    sidebar: &mut Sidebar,
    at: Option<Pos2>,
    rows: &[Row<'_>],
) -> (Vec<(String, Rect)>, Option<sidebar::Event>) {
    let events = at
        .map(|at| vec![Event::PointerMoved(at)])
        .unwrap_or_default();
    let (words, event) = run_frame(ctx, sidebar, rows, None, events);
    let words = words
        .into_iter()
        .map(|(word, at)| (word, Rect::from_min_size(at, vec2(0.0, 0.0))))
        .collect();
    (words, event)
}

/// Shows the names with the pointer on the first tile, then lets the clock rest.
fn settle(ctx: &Context, sidebar: &mut Sidebar, rows: &[Row<'_>], at: Pos2, start: f64) -> f64 {
    run_frame(
        ctx,
        sidebar,
        rows,
        Some(start),
        vec![Event::PointerMoved(at)],
    );
    for step in 1..=25 {
        let time = start + f64::from(step) * 0.02;
        run_frame(ctx, sidebar, rows, Some(time), vec![]);
    }
    start + 0.5
}

fn key_event() -> Event {
    Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn one_row(theme: &Theme) -> [Row<'_>; 1] {
    [Row {
        name: "work",
        icon: Icon::Terminal,
        colour: theme.ui.surface_2,
    }]
}

#[test]
fn a_folded_name_comes_out_only_near_the_rail() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    // Far from the rail the names stay in it: the band that brings them out is short.
    let mut far = Sidebar::default();
    let at = pos2(960.0 - RAIL - 120.0, 29.0);
    let mut seen = Vec::new();
    for _ in 0..30 {
        seen = frame(&ctx, &mut far, Some(at), &rows).0;
    }
    assert!(
        !seen.iter().any(|(word, _)| word == "work"),
        "a name far from the rail stays in it: {seen:?}"
    );
    // Beside the rail it comes out.
    let mut near = Sidebar::default();
    let at = pos2(960.0 - RAIL - 6.0, 29.0);
    let mut seen = Vec::new();
    for _ in 0..30 {
        seen = frame(&ctx, &mut near, Some(at), &rows).0;
    }
    assert!(
        seen.iter().any(|(word, _)| word == "work"),
        "a name beside the rail comes out: {seen:?}"
    );
}

#[test]
fn a_folded_name_list_reaches_down_the_rail() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = [
        Row {
            name: "one",
            icon: Icon::Terminal,
            colour: theme.ui.surface_2,
        },
        Row {
            name: "two",
            icon: Icon::Terminal,
            colour: theme.ui.surface_2,
        },
        Row {
            name: "three",
            icon: Icon::Terminal,
            colour: theme.ui.surface_2,
        },
        Row {
            name: "four",
            icon: Icon::Terminal,
            colour: theme.ui.surface_2,
        },
        Row {
            name: "five",
            icon: Icon::Terminal,
            colour: theme.ui.surface_2,
        },
    ];
    let mut sidebar = Sidebar::default();
    let at = pos2(960.0 - RAIL / 2.0, TILE_TEXT);
    let mut seen = Vec::new();
    for _ in 0..30 {
        seen = frame(&ctx, &mut sidebar, Some(at), &rows).0;
    }
    for name in ["one", "two", "three", "four", "five"] {
        assert!(
            seen.iter().any(|(word, _)| word == name),
            "the name {name} should stay visible: {seen:?}"
        );
    }
}

#[test]
fn a_folded_name_comes_out_over_the_grid() {
    let ctx = trybit_terminal::ui::shell::context("");
    let mut sidebar = Sidebar::default();
    let theme = Theme::default();
    let rows = one_row(&theme);
    // The pointer on the tile: the rail is the rightmost `RAIL` points of a 960 wide
    // screen, and the first tile's middle is `10 + 19` points down.
    let at = pos2(960.0 - RAIL / 2.0, TILE_TEXT);
    let mut seen = Vec::new();
    for _ in 0..30 {
        let (words, _) = frame(&ctx, &mut sidebar, Some(at), &rows);
        seen = words;
    }
    let found = seen
        .iter()
        .find(|(word, _)| word == "work")
        .unwrap_or_else(|| panic!("the folded name was not drawn: {seen:?}"));
    assert!(
        found.1.left() < 960.0 - RAIL,
        "the name is drawn left of the rail, over the grid: {:?}",
        found.1
    );
}

#[test]
fn the_rail_is_slim_and_opens_folded() {
    let sidebar = Sidebar::default();
    assert_eq!(sidebar.width(), RAIL, "only the slim rail takes room");
}

#[test]
fn the_key_toggles_the_one_rail() {
    let mut sidebar = Sidebar::default();
    assert!(sidebar.visible());
    assert_eq!(sidebar.width(), RAIL);
    assert!(!sidebar.toggle(), "the first toggle hides the rail");
    assert_eq!(sidebar.width(), 0.0, "a hidden rail takes no room");
    assert!(sidebar.toggle(), "the next toggle shows it again");
    assert_eq!(sidebar.width(), RAIL);
}

#[test]
fn a_hidden_rail_draws_nothing() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    let mut sidebar = Sidebar::with_visible(false);
    let at = pos2(960.0 - RAIL / 2.0, 29.0);
    let (words, event) = frame(&ctx, &mut sidebar, Some(at), &rows);
    assert!(words.is_empty(), "no name is drawn: {words:?}");
    assert!(event.is_none(), "nothing answers a press");
}

#[test]
fn a_scale_doubles_the_footprint() {
    assert_eq!(sidebar_width(2.0, RAIL), (RAIL * 2.0) as u32);
    assert_eq!(sidebar_width(1.0, RAIL), RAIL as u32);
}

#[test]
fn the_names_keep_until_the_idle_delay_and_hide_at_it() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    let mut sidebar = Sidebar::default();
    let at = pos2(960.0 - RAIL / 2.0, TILE_TEXT);
    let start = 0.0;
    settle(&ctx, &mut sidebar, &rows, at, start);

    // At 1499 ms the names are still out.
    let time = start + 1.499;
    let (words, _) = run_frame(&ctx, &mut sidebar, &rows, Some(time), vec![]);
    assert!(
        words.iter().any(|(word, _)| word == "work"),
        "1499 ms keeps the names: {words:?}"
    );
    // At 1500 ms the fade begins. Run the clock a little further so the fade ends.
    let mut gone = false;
    for step in 0..16 {
        let time = start + 1.5 + f64::from(step) * 0.05;
        let (words, _) = run_frame(&ctx, &mut sidebar, &rows, Some(time), vec![]);
        if !words.iter().any(|(word, _)| word == "work") {
            gone = true;
            break;
        }
    }
    assert!(gone, "1500 ms with no movement hides the names");
    // The tiles keep their hover growth while the names are hidden.
    let tile = sidebar
        .targets()
        .profile
        .expect("the first profile tile is drawn");
    assert!(tile.width() > 38.0, "the tile keeps its growth: {:?}", tile);

    // Pointer movement brings the names back.
    let time = start + 2.5;
    run_frame(
        &ctx,
        &mut sidebar,
        &rows,
        Some(time),
        vec![Event::PointerMoved(pos2(at.x - 3.0, at.y))],
    );
    let mut shown = false;
    for step in 1..=25 {
        let time = start + 2.5 + f64::from(step) * 0.02;
        let (words, _) = run_frame(&ctx, &mut sidebar, &rows, Some(time), vec![]);
        if words.iter().any(|(word, _)| word == "work") {
            shown = true;
            break;
        }
    }
    assert!(shown, "movement shows the names again");
}

#[test]
fn a_key_for_the_terminal_hides_the_names_at_once() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    let mut sidebar = Sidebar::default();
    let at = pos2(960.0 - RAIL / 2.0, TILE_TEXT);
    let start = settle(&ctx, &mut sidebar, &rows, at, 0.0);
    let (words, _) = run_frame(
        &ctx,
        &mut sidebar,
        &rows,
        Some(start + 0.02),
        vec![key_event()],
    );
    assert!(
        !words.iter().any(|(word, _)| word == "work"),
        "a key for the terminal hides the names at once: {words:?}"
    );
}

#[test]
fn a_key_in_a_field_keeps_the_names() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    let mut sidebar = Sidebar::default();
    let at = pos2(960.0 - RAIL / 2.0, TILE_TEXT);
    let start = settle(&ctx, &mut sidebar, &rows, at, 0.0);
    let mut text = String::new();
    // One frame with a focused field, so egui holds the keyboard for it.
    for time in [start + 0.01, start + 0.02] {
        let key = if time > start + 0.015 {
            vec![key_event()]
        } else {
            Vec::new()
        };
        let input = RawInput {
            screen_rect: Some(screen()),
            events: key,
            time: Some(time),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            egui::Area::new(egui::Id::new("field")).show(ctx, |ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut text));
                edit.request_focus();
            });
            sidebar.show(ctx, &Theme::default(), &rows, false);
        });
        let seen: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_string()),
                _ => None,
            })
            .collect();
        if time > start + 0.015 {
            assert!(
                seen.iter().any(|word| word == "work"),
                "a key for a popup field does not hide the names: {seen:?}"
            );
        }
    }
}

#[test]
fn the_rail_and_its_names_sit_on_the_left_edge_when_asked() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    // Far from the left rail the names stay in.
    let mut sidebar = Sidebar::with_side(SidebarSide::Left);
    let far = pos2(960.0 - RAIL - 120.0, TILE_TEXT);
    let mut seen = Vec::new();
    for _ in 0..20 {
        seen = frame(&ctx, &mut sidebar, Some(far), &rows).0;
    }
    assert!(!seen.iter().any(|(word, _)| word == "work"));
    // Beside the left rail the name comes out to the right of it.
    let at = pos2(RAIL / 2.0, TILE_TEXT);
    let mut seen = Vec::new();
    for _ in 0..30 {
        seen = frame(&ctx, &mut sidebar, Some(at), &rows).0;
    }
    let found = seen
        .iter()
        .find(|(word, _)| word == "work")
        .unwrap_or_else(|| panic!("the name on the left rail was not drawn: {seen:?}"));
    assert!(
        found.1.left() > RAIL,
        "the name is drawn right of the left rail, over the grid: {:?}",
        found.1
    );
}

#[test]
fn the_left_rail_opens_its_popup_towards_the_grid() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = one_row(&theme);
    let mut sidebar = Sidebar::with_side(SidebarSide::Left);
    let at = pos2(RAIL / 2.0, TILE_TEXT);
    for _ in 0..5 {
        frame(&ctx, &mut sidebar, Some(at), &rows);
    }
    let snippets = sidebar.targets().snippets.expect("the snippets tile");
    let at = snippets.center();
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let (_, event) = run_frame(
        &ctx,
        &mut sidebar,
        &rows,
        None,
        vec![Event::PointerMoved(at), press(true), press(false)],
    );
    match event {
        Some(sidebar::Event::Snippets { at }) => {
            assert!(
                (at.x - snippets.right()).abs() < 0.01,
                "the snippets list opens on the tile's inner edge, over the grid: {at:?}"
            );
        }
        other => panic!("expected the snippets list, got {other:?}"),
    }
}

#[test]
fn the_layout_mirrors_the_rail_and_keeps_the_grid_width() {
    let right = grid_for((960, 640), (9, 20), 38, 22, RAIL as u32, 0);
    let left = grid_for((960, 640), (9, 20), 38, 22, RAIL as u32, 0);
    assert_eq!(right, left, "the same room is taken from either side");
    assert_eq!(sidebar_offset(1.0, RAIL, SidebarSide::Right), 0);
    assert_eq!(sidebar_offset(1.0, RAIL, SidebarSide::Left), RAIL as u32);
    assert_eq!(
        sidebar_offset(1.0, 0.0, SidebarSide::Left),
        0,
        "a hidden rail moves the grid by nothing"
    );
    assert_eq!(
        sidebar_offset(2.0, RAIL, SidebarSide::Left),
        (RAIL * 2.0) as u32,
        "the offset follows the display scale"
    );
}
