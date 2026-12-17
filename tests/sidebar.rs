//! The sidebar: its footprint in the frame, the three modes, and what the toggle key
//! walks through.

use egui::{pos2, vec2, Context, Event, Pos2, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::icons::Icon;
use trybit_terminal::ui::layout::sidebar_width;
use trybit_terminal::ui::sidebar::{self, Row, Sidebar, RAIL};

/// Runs one frame of the rail with the pointer at `at`, and answers the words the frame
/// drew, with the room each one had to draw in.
fn frame(
    ctx: &Context,
    sidebar: &mut Sidebar,
    at: Option<Pos2>,
    rows: &[Row<'_>],
) -> (Vec<(String, Rect)>, Option<sidebar::Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        events: at
            .map(|at| vec![Event::PointerMoved(at)])
            .unwrap_or_default(),
        ..Default::default()
    };
    let mut event = None;
    let output = ctx.run(input, |ctx| {
        event = sidebar.show(ctx, &Theme::default(), rows);
    });
    let words = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::epaint::Shape::Text(text) => {
                Some((text.galley.text().to_string(), clipped.clip_rect))
            }
            _ => None,
        })
        .collect();
    (words, event)
}

#[test]
fn a_folded_name_comes_out_only_near_the_rail() {
    let ctx = trybit_terminal::ui::shell::context("");
    let theme = Theme::default();
    let rows = [Row {
        name: "work",
        icon: Icon::Terminal,
        colour: theme.ui.surface_2,
    }];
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
    let at = pos2(960.0 - RAIL / 2.0, 10.0 + 19.0);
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
    let rows = [Row {
        name: "work",
        icon: Icon::Terminal,
        colour: theme.ui.surface_2,
    }];
    // The pointer on the tile: the rail is the rightmost `RAIL` points of a 960 wide
    // screen, and the first tile's middle is `10 + 19` points down.
    let at = pos2(960.0 - RAIL / 2.0, 10.0 + 19.0);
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
    let rows = [Row {
        name: "work",
        icon: Icon::Terminal,
        colour: theme.ui.surface_2,
    }];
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
