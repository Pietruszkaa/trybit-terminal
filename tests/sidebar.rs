//! The sidebar: its footprint in the frame, the three modes, and what the toggle key
//! walks through.

use trybit_terminal::config::SidebarMode;
use trybit_terminal::ui::layout::{grid_for, sidebar_width};
use trybit_terminal::ui::sidebar::{Sidebar, RAIL, WIDE};

#[test]
fn the_rail_is_slim_and_opens_folded() {
    let sidebar = Sidebar::default();
    assert_eq!(sidebar.mode(), SidebarMode::Folded);
    assert_eq!(sidebar.width(), RAIL, "only the slim rail takes room");
}

#[test]
fn the_key_walks_the_three_modes() {
    let mut sidebar = Sidebar::default();
    assert_eq!(sidebar.cycle(), SidebarMode::Dynamic);
    assert_eq!(sidebar.width(), RAIL, "dynamic rests as the rail");
    assert_eq!(sidebar.cycle(), SidebarMode::Unfolded);
    assert_eq!(sidebar.width(), WIDE, "unfolded takes the whole panel");
    assert_eq!(sidebar.cycle(), SidebarMode::Folded);
}

#[test]
fn only_the_unfolded_panel_moves_the_grid() {
    let cell = (9, 20);
    let folded = grid_for((2560, 1440), cell, 38, 22, sidebar_width(1.0, RAIL), 0);
    let unfolded = grid_for((2560, 1440), cell, 38, 22, sidebar_width(1.0, WIDE), 0);
    assert_eq!(
        folded.0 - unfolded.0,
        ((WIDE - RAIL) / 9.0) as u16,
        "the panel's own width comes out of the grid"
    );
    assert_eq!(folded.1 - unfolded.1, 0, "the column takes no rows");
}

#[test]
fn a_scale_doubles_the_footprint() {
    assert_eq!(sidebar_width(2.0, RAIL), (RAIL * 2.0) as u32);
    assert_eq!(sidebar_width(1.0, RAIL), RAIL as u32);
}
