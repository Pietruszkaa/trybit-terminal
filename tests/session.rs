//! A session is a real child on a real pty. These tests start `sh` and check what
//! reaches the screen, so they cover the pty, the reader thread and the adapter.

use std::thread;
use std::time::{Duration, Instant};

use trybit_terminal::emulator::{Geometry, Key, Mods, Policy};
use trybit_terminal::pty::CellSize;
use trybit_terminal::session::Session;

fn cell() -> CellSize {
    CellSize {
        width: 9,
        height: 20,
    }
}

fn session(program: &str, args: &[&str], rows: usize, cols: usize) -> Session {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    Session::spawn(
        program,
        &args,
        Geometry::with_cell(rows, cols, 9, 20),
        cell(),
        Policy::default(),
        || {},
    )
    .expect("the session must start")
}

/// The visible screen as text, one line per row.
fn text(session: &mut Session) -> String {
    session
        .cells()
        .iter()
        .map(|row| row.iter().map(|cell| cell.ch).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_view_scrolls_back_into_the_scrollback() {
    let mut session = session("sh", &["-c", "seq 1 40"], 6, 20);
    assert!(
        wait_for(&mut session, "40", Duration::from_secs(5)),
        "the output arrives"
    );
    let bottom = text(&mut session);
    session.scroll_by(3);
    let back = text(&mut session);
    assert_ne!(bottom, back, "the view moved up");
    assert!(
        back.contains("35"),
        "the rows above the newest line are shown: {back}"
    );
    // The view stops at the oldest line still kept, however far the wheel turns.
    session.scroll_by(10_000);
    assert!(text(&mut session).contains('1'), "the oldest line is kept");
    session.scroll_to_bottom();
    assert_eq!(text(&mut session), bottom, "a key puts the view back");
}

#[test]
fn words_said_into_a_gone_session_reach_the_screen() {
    // A pane whose child is gone has no one left to print to it, so the shell writes the
    // words itself: that is how a lost connection says so.
    let mut session = session("sh", &["-c", "exit 0"], 6, 40);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) && session.exit_code().is_none() {
        session.poll();
        thread::sleep(Duration::from_millis(10));
    }
    session.say("connection lost");
    session.poll();
    let screen = text(&mut session);
    assert!(screen.contains("connection lost"), "{screen}");
}

/// Polls the session until `needle` is on the screen, or the timeout passes.
fn wait_for(session: &mut Session, needle: &str, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        session.poll();
        if text(session).contains(needle) {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn type_text(session: &mut Session, text: &str) {
    for ch in text.chars() {
        session
            .key(Key::Char(ch), Mods::default())
            .expect("a key must encode");
    }
}

#[test]
fn output_from_the_child_reaches_the_screen() {
    let mut session = session("sh", &["-c", "echo hello-from-the-pty; sleep 2"], 24, 80);
    assert!(
        wait_for(&mut session, "hello-from-the-pty", Duration::from_secs(5)),
        "the child's output must reach the emulator"
    );
}

#[test]
fn keys_reach_the_child_and_its_answer_comes_back() {
    let mut session = session("sh", &[], 24, 80);
    thread::sleep(Duration::from_millis(300));
    // The typed text is not the answer, so a match cannot come from the echo.
    type_text(&mut session, "echo $((6*7))");
    session
        .key(Key::Enter, Mods::default())
        .expect("Enter must encode");
    assert!(
        wait_for(&mut session, "42", Duration::from_secs(5)),
        "the shell must answer the command we typed"
    );
}

#[test]
fn a_resize_reaches_the_child() {
    let mut session = session("sh", &[], 24, 80);
    thread::sleep(Duration::from_millis(300));
    session
        .resize(Geometry::with_cell(10, 40, 9, 20))
        .expect("the resize must reach the pty");
    type_text(&mut session, "stty size");
    session
        .key(Key::Enter, Mods::default())
        .expect("Enter must encode");
    assert!(
        wait_for(&mut session, "10 40", Duration::from_secs(5)),
        "the child must see the new size"
    );
}

#[test]
fn pasted_text_is_written_as_it_is() {
    let mut session = session("sh", &["-c", "read line; echo got:$line"], 24, 80);
    thread::sleep(Duration::from_millis(300));
    session.paste("abc\n").expect("the paste must be written");
    assert!(
        wait_for(&mut session, "got:abc", Duration::from_secs(5)),
        "the child must read the pasted line"
    );
}

#[test]
fn the_exit_code_is_reported() {
    let mut session = session("sh", &["-c", "exit 3"], 24, 80);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        session.poll();
        if session.exit_code() == Some(3) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the exit code must be 3, got {:?}", session.exit_code());
}

#[test]
fn a_wide_grid_keeps_its_own_size() {
    let mut session = session("sh", &[], 40, 120);
    thread::sleep(Duration::from_millis(300));
    type_text(&mut session, "stty size");
    session
        .key(Key::Enter, Mods::default())
        .expect("Enter must encode");
    assert!(
        wait_for(&mut session, "40 120", Duration::from_secs(5)),
        "a session keeps the size it was started with"
    );
}

#[test]
fn two_panes_keep_their_own_pty_sizes() {
    let mut left = session("sh", &[], 10, 40);
    let mut right = session("sh", &[], 12, 60);
    thread::sleep(Duration::from_millis(300));
    for (session, size) in [(&mut left, "10 40"), (&mut right, "12 60")] {
        type_text(session, "stty size");
        session
            .key(Key::Enter, Mods::default())
            .expect("Enter must encode");
        assert!(
            wait_for(session, size, Duration::from_secs(5)),
            "each pane must report its own size: {size}"
        );
    }
}

#[test]
fn a_child_that_exits_without_output_is_seen() {
    // Nothing is printed, so only the exit check can report the end.
    let mut session = session("sh", &["-c", "exit 7"], 24, 80);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        session.poll();
        if session.exit_code() == Some(7) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!(
        "a silent exit must be visible, got {:?}",
        session.exit_code()
    );
}

/// The config's scrollback reaches the emulator: the policy is no longer the default.
#[test]
fn the_configured_scrollback_reaches_the_emulator() {
    use std::path::Path;
    use trybit_terminal::config::Config;

    let config = Config::parse("scrollback = 40\n", Path::new(".")).expect("config");
    assert_eq!(config.scrollback, 40, "a non-default value in the file");

    let args = vec!["-c".to_string(), "seq 1 600".to_string()];
    let mut session = Session::spawn(
        "/bin/sh",
        &args,
        Geometry::with_cell(24, 80, 9, 20),
        cell(),
        Policy {
            scrollback: config.scrollback,
        },
        || {},
    )
    .expect("the session must start");

    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        session.poll();
        if session.scrollback_rows() >= 40 {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let kept = session.scrollback_rows();
    assert!(
        (1..=40).contains(&kept),
        "600 lines must leave at most the 40 the config asked for, not {kept}"
    );
}

#[test]
fn a_plain_shell_can_start_in_a_given_working_directory() {
    let dir = std::env::temp_dir().join(format!("trybit-session-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp directory");
    let mut session = Session::spawn_with_env_in(
        "/bin/sh",
        &[],
        &[],
        Some(&dir),
        Geometry::with_cell(24, 80, 9, 20),
        cell(),
        Policy::default(),
        || {},
    )
    .expect("the session must start");
    thread::sleep(Duration::from_millis(300));
    type_text(&mut session, "pwd");
    session
        .key(Key::Enter, Mods::default())
        .expect("Enter must encode");
    let expected = dir.canonicalize().unwrap_or(dir.clone());
    assert!(
        wait_for(
            &mut session,
            &expected.display().to_string(),
            Duration::from_secs(5)
        ),
        "the shell must print the directory it started in: {}",
        expected.display()
    );
    assert_eq!(
        session.cwd().and_then(|path| path.canonicalize().ok()),
        Some(expected),
        "the session reports the directory it is working in"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scrollback_text_is_saved_and_put_back_above_a_new_session() {
    let mut first = session("sh", &["-c", "seq 1 30"], 6, 20);
    assert!(
        wait_for(&mut first, "30", Duration::from_secs(5)),
        "the output arrives"
    );
    let history = first.history_lines();
    assert!(history.iter().any(|line| line == "1"), "{history:?}");
    assert!(history.iter().any(|line| line == "30"), "{history:?}");

    let mut second = session("sh", &["-c", "sleep 5"], 6, 20);
    second.restore_history(&history);
    let restored = second.history_lines();
    assert!(
        restored.iter().any(|line| line == "1"),
        "the oldest saved line is above the new screen: {restored:?}"
    );
    assert!(
        restored.iter().any(|line| line == "30"),
        "the newest saved line is there too: {restored:?}"
    );
    assert!(
        second.scrollback_rows() > 0,
        "the saved text fills scrollback"
    );
}
