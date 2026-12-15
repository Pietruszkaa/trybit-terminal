//! The status bar: the numbers it shows, the icons beside them, and the switches that take
//! each one away. The drawing itself is one panel, so a frame of every switch and every
//! progress state is run to prove it does not fall over; the words are checked without a
//! window.

use egui::{pos2, vec2, Context, RawInput, Rect};
use trybit_terminal::config::{Status, StatusStyle};
use trybit_terminal::emulator::Progress;
use trybit_terminal::stats::{Disk, Stats};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::icons::Icon;
use trybit_terminal::ui::status_bar::{network, scrolled, segments, show, HEIGHT};

fn stats() -> Stats {
    Stats {
        cpu: 42.4,
        memory_used: 5_200_000_000,
        memory_total: 16_000_000_000,
        disks: vec![
            Disk {
                mount: "/".to_string(),
                used: 205 << 30,
                total: 500 << 30,
            },
            Disk {
                mount: "/home".to_string(),
                used: 1 << 39,
                total: 2 << 40,
            },
        ],
        rx: 1_200_000.0,
        tx: 40_000.0,
    }
}

fn words(segments: &[trybit_terminal::ui::status_bar::Segment]) -> Vec<&str> {
    segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect()
}

#[test]
fn the_segments_name_the_processor_memory_and_disks() {
    let shown = segments(&stats(), &Status::default());
    assert_eq!(
        words(&shown),
        ["42%", "5.2 GB / 16.0 GB", "/ 41%", "/home 25%"]
    );
    let icons: Vec<Icon> = shown.iter().map(|segment| segment.icon).collect();
    assert_eq!(icons, [Icon::Cpu, Icon::Memory, Icon::Disk, Icon::Disk]);
}

#[test]
fn every_switch_takes_its_own_segment_away() {
    let base = Status::default();
    let cpu_off = Status { cpu: false, ..base };
    assert_eq!(words(&segments(&stats(), &cpu_off))[0], "5.2 GB / 16.0 GB");
    let memory_off = Status {
        memory: false,
        ..base
    };
    assert_eq!(words(&segments(&stats(), &memory_off))[0], "42%");
    let disk_off = Status {
        disk: false,
        ..base
    };
    assert_eq!(segments(&stats(), &disk_off).len(), 2);
    let all_off = Status {
        cpu: false,
        memory: false,
        disk: false,
        network: false,
        progress: false,
    };
    assert!(segments(&stats(), &all_off).is_empty());
    assert!(network(&stats(), &all_off).is_empty());
}

#[test]
fn the_network_reads_as_a_rate_under_two_arrows() {
    let shown = network(&stats(), &Status::default());
    assert_eq!(words(&shown), ["1.2 MB/s", "40.0 kB/s"]);
    assert_eq!(
        shown.iter().map(|segment| segment.icon).collect::<Vec<_>>(),
        [Icon::Down, Icon::Up]
    );
}

#[test]
fn a_bar_with_no_memory_to_show_says_nothing_about_it() {
    let stats = Stats {
        memory_total: 0,
        ..stats()
    };
    let shown = segments(&stats, &Status::default());
    assert!(
        !shown.iter().any(|segment| segment.icon == Icon::Memory),
        "an unknown memory total is not a zero"
    );
}

#[test]
fn a_frame_draws_for_every_progress_state_and_every_switch() {
    let ctx = Context::default();
    let theme = Theme::default();
    let states = [
        Progress::None,
        Progress::Value(0.5),
        Progress::Error(0.25),
        Progress::Busy,
    ];
    for status in [
        Status::default(),
        Status {
            cpu: false,
            memory: false,
            disk: false,
            network: false,
            progress: false,
        },
    ] {
        for progress in states {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, HEIGHT))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                show(
                    ctx,
                    &theme,
                    &stats(),
                    progress,
                    None,
                    &status,
                    StatusStyle::default(),
                );
                show(
                    ctx,
                    &theme,
                    &stats(),
                    progress,
                    None,
                    &status,
                    StatusStyle::Bars,
                );
                // A view above the newest line adds a word of its own.
                show(
                    ctx,
                    &theme,
                    &stats(),
                    progress,
                    Some(12),
                    &status,
                    StatusStyle::default(),
                );
            });
        }
    }
}

/// A view above the newest line says how far back it is, and is not a reading of the
/// machine: no share, and its own word.
#[test]
fn a_view_above_the_newest_line_says_how_far_back_it_is() {
    let segment = scrolled(12);
    assert_eq!(segment.text, "12 back");
    assert_eq!(segment.icon, Icon::Up);
    assert_eq!(segment.share, None, "it is not a share of anything");
}
