//! The phase 4 criterion "vim, less, tmux and a system monitor behave", checked
//! headless: each program runs on a real pty and we read the screen the emulator
//! built. The monitor here is `btop`, which is installed; `htop` is not.

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use trybit_terminal::emulator::{Geometry, Key, Mods, Policy};
use trybit_terminal::pty::CellSize;
use trybit_terminal::session::Session;

fn session(program: &str, args: &[&str]) -> Session {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    Session::spawn(
        program,
        &args,
        Geometry::with_cell(24, 80, 9, 20),
        CellSize {
            width: 9,
            height: 20,
        },
        Policy::default(),
        || {},
    )
    .expect("the session must start")
}

fn text(session: &mut Session) -> String {
    session
        .cells()
        .iter()
        .map(|row| row.iter().map(|cell| cell.ch).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn wait_for(session: &mut Session, needle: &str, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        session.poll();
        if text(session).contains(needle) {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

fn send(session: &mut Session, keys: &[(Key, Mods)]) {
    for (key, mods) in keys {
        session.key(*key, *mods).expect("a key must encode");
    }
}

fn wait_for_exit(session: &mut Session, timeout: Duration) -> Option<u32> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        session.poll();
        if let Some(code) = session.exit_code() {
            return Some(code);
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

/// The interesting part of the screen: the non-empty lines, trimmed and joined.
fn summary(session: &mut Session) -> String {
    text(session)
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn installed(program: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {program}"))
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[test]
fn vim_draws_and_quits() {
    let mut session = session("vim", &["-u", "NONE", "-N", "-n"]);
    assert!(
        wait_for(&mut session, "~", Duration::from_secs(10)),
        "vim must draw its empty buffer"
    );
    eprintln!("vim showed: {}", summary(&mut session));
    send(
        &mut session,
        &[
            (Key::Char(':'), Mods::default()),
            (Key::Char('q'), Mods::default()),
            (Key::Char('!'), Mods::default()),
            (Key::Enter, Mods::default()),
        ],
    );
    assert_eq!(
        wait_for_exit(&mut session, Duration::from_secs(10)),
        Some(0),
        "vim must quit cleanly"
    );
}

#[test]
fn less_shows_a_file_and_quits() {
    let path = std::env::temp_dir().join("trybit-less-marker.txt");
    fs::write(&path, "less-marker line\n").expect("the temp file must be writable");
    let mut session = session("less", &[path.to_str().expect("a utf-8 path")]);
    assert!(
        wait_for(&mut session, "less-marker", Duration::from_secs(10)),
        "less must show the file"
    );
    eprintln!("less showed: {}", summary(&mut session));
    send(&mut session, &[(Key::Char('q'), Mods::default())]);
    assert_eq!(
        wait_for_exit(&mut session, Duration::from_secs(10)),
        Some(0),
        "less must quit cleanly"
    );
    let _ = fs::remove_file(&path);
}

#[test]
fn nano_draws_and_quits() {
    let path = std::env::temp_dir().join("trybit-nano-marker.txt");
    fs::write(&path, "nano-marker\n").expect("the temp file must be writable");
    let mut session = session("nano", &[path.to_str().expect("a utf-8 path")]);
    assert!(
        wait_for(&mut session, "GNU nano", Duration::from_secs(10)),
        "nano must draw its header"
    );
    eprintln!("nano showed: {}", summary(&mut session));
    send(
        &mut session,
        &[(
            Key::Char('x'),
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        )],
    );
    assert_eq!(
        wait_for_exit(&mut session, Duration::from_secs(10)),
        Some(0),
        "nano must quit cleanly"
    );
    let _ = fs::remove_file(&path);
}

#[test]
fn tmux_starts_a_session() {
    if !installed("tmux") {
        eprintln!("skipped: tmux is not installed on this machine");
        return;
    }
    let mut session = session(
        "tmux",
        &["-L", "trybit-test", "new-session", "echo tmux-ok; sleep 5"],
    );
    let shown = wait_for(&mut session, "tmux-ok", Duration::from_secs(15));
    assert!(
        shown,
        "tmux must run its command, the screen was:\n{}",
        text(&mut session)
    );
    eprintln!("tmux showed: {}", summary(&mut session));
    let _ = std::process::Command::new("tmux")
        .args(["-L", "trybit-test", "kill-server"])
        .status();
}

#[test]
fn btop_draws_its_header() {
    if !installed("btop") {
        eprintln!("skipped: btop is not installed on this machine");
        return;
    }
    let mut session = session("btop", &[]);
    let shown = wait_for_any(&mut session, &["btop", "cpu"], Duration::from_secs(15));
    let screen = text(&mut session);
    assert!(
        shown,
        "btop must draw its header, the screen was:\n{screen}"
    );
    eprintln!("btop showed: {}", summary(&mut session));
    let lower = screen.to_lowercase();
    assert!(
        lower.contains("mem") || lower.contains("cpu"),
        "btop must show its resource panes, the screen was:\n{screen}"
    );
    send(&mut session, &[(Key::Char('q'), Mods::default())]);
    assert!(
        wait_for_exit(&mut session, Duration::from_secs(10)).is_some(),
        "btop must quit, the screen was:\n{}",
        text(&mut session)
    );
}

/// Waits until any of `needles` is on the screen.
fn wait_for_any(session: &mut Session, needles: &[&str], timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        session.poll();
        let screen = text(session).to_lowercase();
        if needles.iter().any(|needle| screen.contains(needle)) {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}
