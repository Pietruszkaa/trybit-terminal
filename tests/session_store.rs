//! The session file: a saved window round-trips through TOML, and malformed files are
//! refused without building a broken layout.

use std::collections::HashMap;
use std::path::PathBuf;

use trybit_terminal::mux::{Axis, Mux, Node, PaneId};
use trybit_terminal::session_store::{PaneState, WindowState};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "trybit-session-store-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("a temp directory");
    dir
}

fn sample() -> (Mux, HashMap<PaneId, PaneState>) {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.resize_focused(0.2);
    mux.rename_tab(0, Some("work".to_string()));
    mux.set_pinned(0, true);
    mux.new_tab(2);
    mux.rename_tab(1, Some("logs".to_string()));
    let mut states = HashMap::new();
    states.insert(
        0,
        PaneState {
            profile: None,
            cwd: Some("/tmp".to_string()),
            scrollback: vec!["$ seq 1 3".to_string(), "1".to_string(), "2".to_string()],
        },
    );
    states.insert(
        1,
        PaneState {
            profile: Some("box".to_string()),
            cwd: None,
            scrollback: Vec::new(),
        },
    );
    states.insert(
        2,
        PaneState {
            profile: None,
            cwd: None,
            scrollback: vec![String::new(), "last line".to_string()],
        },
    );
    (mux, states)
}

#[test]
fn a_saved_window_round_trips_through_toml() {
    let (mux, states) = sample();
    let state = WindowState::capture(&mux, &states);
    let text = state.to_toml().expect("the session writes");
    assert!(text.contains("[[tabs]]"), "{text}");
    assert!(text.contains("[[tabs.nodes]]"), "{text}");
    let parsed = WindowState::from_toml(&text).expect("the session reads");
    let mut restored = parsed.into_restored().expect("a mux");
    assert_eq!(
        restored.mux.active(),
        1,
        "the unpinned active tab stays active"
    );
    assert_eq!(restored.mux.tabs().len(), 2);
    assert_eq!(restored.mux.tabs()[0].name.as_deref(), Some("work"));
    assert!(restored.mux.tabs()[0].pinned);
    assert_eq!(restored.mux.tabs()[1].name.as_deref(), Some("logs"));
    assert_eq!(
        restored.mux.tabs()[0].rects(trybit_terminal::mux::Rect::new(0, 1, 80, 23)),
        {
            let originals = mux.tabs()[0].rects(trybit_terminal::mux::Rect::new(0, 1, 80, 23));
            let fresh: Vec<PaneId> = restored.mux.tabs()[0].panes();
            originals
                .into_iter()
                .zip(fresh)
                .map(|((_, rect), pane)| (pane, rect))
                .collect::<Vec<_>>()
        },
        "the split and its ratio survive"
    );
    let panes: Vec<PaneId> = restored.mux.tabs()[0].panes();
    assert_eq!(panes.len(), 2);
    let first = restored.panes.get(&panes[0]).expect("pane 0 state");
    assert_eq!(first.cwd.as_deref(), Some("/tmp"));
    assert_eq!(first.scrollback, states[&0].scrollback);
    let second = restored.panes.get(&panes[1]).expect("pane 1 state");
    assert_eq!(second.profile.as_deref(), Some("box"));
    assert_eq!(
        restored.mux.next_pane(),
        3,
        "fresh pane numbers follow all panes"
    );
}

#[test]
fn the_file_is_written_beside_its_path_and_a_missing_one_is_not_an_error() {
    let dir = temp_dir("file");
    let path = dir.join("session.toml");
    assert!(WindowState::load(&path)
        .expect("a missing file is fine")
        .is_none());
    let (mux, states) = sample();
    let state = WindowState::capture(&mux, &states);
    state.save(&path).expect("the file writes");
    assert!(
        !dir.join("session.toml.tmp").exists(),
        "no temp file is left"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(
            mode, 0o600,
            "the session file is readable only by its owner"
        );
    }
    let loaded = WindowState::load(&path)
        .expect("the file reads")
        .expect("the file exists");
    assert_eq!(loaded.tabs.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_malformed_session_is_refused() {
    assert!(WindowState::from_toml("not toml = [").is_err());
    assert!(WindowState::from_toml("active = 0\n").is_err(), "no tabs");
    let good = r#"
active = 0

[[tabs]]
focus = 0
root = 0

[[tabs.nodes]]
pane = 0

[[tabs.panes]]
profile = "box"
"#;
    assert!(WindowState::from_toml(good).is_ok());
    let bad_pane = good.replace("pane = 0", "pane = 4");
    let err = WindowState::from_toml(&bad_pane).expect_err("a missing pane");
    assert!(err.contains("pane"), "{err}");
    let bad_ratio = r#"
active = 0

[[tabs]]
focus = 1
root = 2

[[tabs.nodes]]
pane = 0

[[tabs.nodes]]
pane = 1

[[tabs.nodes]]
axis = "horizontal"
ratio = 0.95
first = 0
second = 1

[[tabs.panes]]
[[tabs.panes]]
"#;
    let err = WindowState::from_toml(bad_ratio).expect_err("a bad ratio");
    assert!(err.contains("ratio"), "{err}");
    let cycle = r#"
active = 0

[[tabs]]
focus = 0
root = 0

[[tabs.nodes]]
axis = "horizontal"
ratio = 0.5
first = 0
second = 1

[[tabs.nodes]]
pane = 0

[[tabs.panes]]
"#;
    let err = WindowState::from_toml(cycle).expect_err("a cycle");
    assert!(err.contains("used twice"), "{err}");
    let missing = "active = 0\n[[tabs]]\nfocus = 0\nroot = 0\nnodes = []\npanes = []\n";
    assert!(WindowState::from_toml(missing).is_err());
}

#[test]
fn restoring_normalises_pinned_order_and_keeps_the_tree_shapes() {
    let mut mux = Mux::new(10);
    mux.split(11, Axis::Vertical).expect("split");
    mux.rename_tab(0, Some("pinned".to_string()));
    mux.new_tab(12);
    mux.rename_tab(1, Some("plain".to_string()));
    mux.set_pinned(0, true);
    let mut states = HashMap::new();
    for pane in mux.tabs().iter().flat_map(|tab| tab.panes()) {
        states.insert(pane, PaneState::default());
    }
    let state = WindowState::capture(&mux, &states);
    let restored = WindowState::from_toml(&state.to_toml().expect("write"))
        .expect("read")
        .into_restored()
        .expect("mux");
    assert_eq!(restored.mux.tabs()[0].name.as_deref(), Some("pinned"));
    assert!(restored.mux.tabs()[0].pinned);
    assert_eq!(restored.mux.tabs()[1].name.as_deref(), Some("plain"));
    assert!(matches!(restored.mux.tabs()[0].root, Node::Split { .. }));
}
