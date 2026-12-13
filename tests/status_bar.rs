//! The status bar: the words it shows, and the switches that take each one away. The
//! drawing itself is one panel, so a frame of every switch and every progress state is
//! run to prove it does not fall over; the words are checked without a window.

use egui::{pos2, vec2, Context, RawInput, Rect};
use trybit_terminal::config::Status;
use trybit_terminal::emulator::Progress;
use trybit_terminal::stats::{Disk, Stats};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::status_bar::{network, segments, show, HEIGHT};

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
            Disk {
                mount: "/data".to_string(),
                used: 1,
                total: 2 << 40,
            },
        ],
        rx: 1_200_000.0,
        tx: 40_000.0,
    }
}

#[test]
fn the_segments_name_the_processor_memory_and_disks() {
    let words = segments(&stats(), &Status::default());
    assert_eq!(
        words,
        [
            "CPU 42%",
            "RAM 5.2 GB / 16.0 GB",
            "DISK / 41%",
            "DISK /home 25%"
        ]
    );
}

#[test]
fn every_switch_takes_its_own_segment_away() {
    let base = Status::default();
    let cpu_off = Status { cpu: false, ..base };
    assert_eq!(segments(&stats(), &cpu_off)[0], "RAM 5.2 GB / 16.0 GB");
    let memory_off = Status {
        memory: false,
        ..base
    };
    assert_eq!(segments(&stats(), &memory_off)[0], "CPU 42%");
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
    assert_eq!(network(&stats(), &all_off), None);
}

#[test]
fn the_network_reads_as_a_rate() {
    assert_eq!(
        network(&stats(), &Status::default()).expect("the switch is on"),
        format!("{} 1.2 MB/s   {} 40.0 kB/s", '\u{2193}', '\u{2191}')
    );
}

#[test]
fn a_bar_with_no_memory_to_show_says_nothing_about_it() {
    let stats = Stats {
        memory_total: 0,
        ..stats()
    };
    let words = segments(&stats, &Status::default());
    assert!(
        !words.iter().any(|word| word.starts_with("RAM")),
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
                show(ctx, &theme, &stats(), progress, &status);
            });
        }
    }
}
