//! The window's session file: tabs, splits, names, pins, profiles, working directories
//! and scrollback text, saved between runs and read back into a fresh [`Mux`].
//!
//! The file is TOML beside the config file. Layout nodes are a flat list by index so
//! the format stays plain TOML; every index and pane is checked before a tree is built.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::mux::{Axis, Mux, Node, PaneId, Tab};

/// How many tabs and panes one saved window may hold, and how many history lines one
/// pane keeps in the file.
pub const MAX_TABS: usize = 256;
pub const MAX_PANES: usize = 64;
pub const MAX_SCROLLBACK_LINES: usize = 5000;
/// A session file larger than this is refused before it is read into memory.
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The longest single scrollback line kept in the file.
const MAX_LINE_CHARS: usize = 4096;

/// What a saved pane needs to start again and look as it did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaneState {
    /// The profile the pane was opened with, when it had one.
    pub profile: Option<String>,
    /// The working directory of a plain shell, when the system could read it.
    pub cwd: Option<String>,
    /// The text of the lines the pane kept, oldest first.
    pub scrollback: Vec<String>,
}

/// One saved tab: its custom name, pin, split tree, focus and pane states.
#[derive(Debug, Clone, PartialEq)]
pub struct TabState {
    pub title: Option<String>,
    pub pinned: bool,
    pub root: Node,
    pub focus: PaneId,
    pub panes: Vec<(PaneId, PaneState)>,
}

/// A saved window, in memory, before it is written or after it is validated.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    pub active: usize,
    pub tabs: Vec<TabState>,
}

/// What loading a session gives the app: a fresh mux, and the state of each new pane.
pub struct Restored {
    pub mux: Mux,
    pub panes: HashMap<PaneId, PaneState>,
}

impl WindowState {
    /// Reads the current window into a snapshot. A pane missing from `states` is saved
    /// with empty state.
    pub fn capture(mux: &Mux, states: &HashMap<PaneId, PaneState>) -> Self {
        let tabs = mux
            .tabs()
            .iter()
            .map(|tab| TabState {
                title: tab.name.clone(),
                pinned: tab.pinned,
                root: tab.root.clone(),
                focus: tab.focus,
                panes: tab
                    .panes()
                    .into_iter()
                    .map(|pane| (pane, states.get(&pane).cloned().unwrap_or_default()))
                    .collect(),
            })
            .collect();
        Self {
            active: mux.active(),
            tabs,
        }
    }

    /// Writes this window as TOML in the session file's shape.
    pub fn to_toml(&self) -> Result<String, String> {
        let mut tabs = Vec::with_capacity(self.tabs.len());
        for tab in &self.tabs {
            let panes: Vec<PaneId> = tab.panes.iter().map(|(pane, _)| *pane).collect();
            let mut nodes = Vec::new();
            let root = encode_node(&tab.root, &panes, &mut nodes)?;
            let focus = panes
                .iter()
                .position(|pane| *pane == tab.focus)
                .ok_or_else(|| "the focused pane is not in the tab".to_string())?;
            let panes = tab
                .panes
                .iter()
                .map(|(_, state)| {
                    let mut scrollback = state.scrollback.clone();
                    if scrollback.len() > MAX_SCROLLBACK_LINES {
                        scrollback.drain(..scrollback.len() - MAX_SCROLLBACK_LINES);
                    }
                    for line in &mut scrollback {
                        if line.chars().count() > MAX_LINE_CHARS {
                            *line = line.chars().take(MAX_LINE_CHARS).collect();
                        }
                    }
                    FilePane {
                        profile: state
                            .profile
                            .clone()
                            .map(|name| name.trim().to_string())
                            .filter(|name| !name.is_empty()),
                        cwd: state.cwd.clone().filter(|cwd| !cwd.is_empty()),
                        scrollback,
                    }
                })
                .collect();
            tabs.push(FileTab {
                title: tab.title.clone(),
                pinned: tab.pinned,
                focus,
                root,
                nodes,
                panes,
            });
        }
        let file = FileSession {
            active: self.active,
            tabs,
        };
        toml::to_string(&file).map_err(|err| format!("cannot write the session: {err}"))
    }

    /// Parses and checks a session file. Every layout index, leaf and pane must be valid.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let file: FileSession =
            toml::from_str(text).map_err(|err| format!("cannot read the session: {err}"))?;
        if file.tabs.is_empty() {
            return Err("the session has no tabs".to_string());
        }
        if file.tabs.len() > MAX_TABS {
            return Err(format!(
                "the session has {} tabs, more than the {MAX_TABS} it may hold",
                file.tabs.len()
            ));
        }
        if file.active >= file.tabs.len() {
            return Err(format!(
                "active tab {} is not among the {} tabs",
                file.active,
                file.tabs.len()
            ));
        }
        let mut next: PaneId = 0;
        let mut tabs = Vec::with_capacity(file.tabs.len());
        for (index, raw) in file.tabs.into_iter().enumerate() {
            let at = index + 1;
            if raw.panes.is_empty() {
                return Err(format!("tab {at} has no panes"));
            }
            if raw.panes.len() > MAX_PANES {
                return Err(format!(
                    "tab {at} has {} panes, more than the {MAX_PANES} it may hold",
                    raw.panes.len()
                ));
            }
            if raw.nodes.len() > 2 * MAX_PANES {
                return Err(format!("tab {at} has too many layout nodes"));
            }
            if raw.root >= raw.nodes.len() {
                return Err(format!("tab {at} has no root layout node"));
            }
            if raw.focus >= raw.panes.len() {
                return Err(format!("tab {at} focuses a pane it does not have"));
            }
            let ids: Vec<PaneId> = (0..raw.panes.len())
                .map(|_| {
                    let id = next;
                    next += 1;
                    id
                })
                .collect();
            let mut used = vec![false; raw.nodes.len()];
            let mut seen = vec![false; raw.panes.len()];
            let root = build_node(raw.root, &raw.nodes, &ids, &mut used, &mut seen)
                .map_err(|err| format!("tab {at}: {err}"))?;
            if let Some(unused) = used.iter().position(|used| !used) {
                return Err(format!("tab {at}: layout node {unused} is not used"));
            }
            if let Some(missing) = seen.iter().position(|seen| !seen) {
                return Err(format!("tab {at}: pane {missing} is not in the layout"));
            }
            let focus = ids[raw.focus];
            if !root.contains(focus) {
                return Err(format!("tab {at} focuses a pane outside its layout"));
            }
            let panes = raw
                .panes
                .into_iter()
                .zip(ids.iter().copied())
                .map(|(pane, id)| {
                    let mut scrollback = pane.scrollback;
                    if scrollback.len() > MAX_SCROLLBACK_LINES {
                        scrollback.drain(..scrollback.len() - MAX_SCROLLBACK_LINES);
                    }
                    for line in &mut scrollback {
                        if line.chars().count() > MAX_LINE_CHARS {
                            *line = line.chars().take(MAX_LINE_CHARS).collect();
                        }
                    }
                    let state = PaneState {
                        profile: pane
                            .profile
                            .map(|name| name.trim().to_string())
                            .filter(|name| !name.is_empty()),
                        cwd: pane.cwd.filter(|cwd| !cwd.is_empty()),
                        scrollback,
                    };
                    (id, state)
                })
                .collect();
            tabs.push(TabState {
                title: raw
                    .title
                    .map(|title| title.trim().to_string())
                    .filter(|title| !title.is_empty()),
                pinned: raw.pinned,
                root,
                focus,
                panes,
            });
        }
        Ok(Self {
            active: file.active,
            tabs,
        })
    }

    /// Builds a fresh mux from the snapshot. Pinned tabs are put at the front and the
    /// focus stays on the active tab's pane.
    pub fn into_restored(self) -> Option<Restored> {
        let mut panes = HashMap::new();
        let mut tabs = Vec::with_capacity(self.tabs.len());
        for tab in self.tabs {
            for (pane, state) in &tab.panes {
                panes.insert(*pane, state.clone());
            }
            tabs.push(Tab {
                root: tab.root,
                focus: tab.focus,
                name: tab.title,
                pinned: tab.pinned,
            });
        }
        let mux = Mux::restore(tabs, self.active)?;
        Some(Restored { mux, panes })
    }

    /// Writes the session file atomically: a temporary file beside it, then a rename.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = self.to_toml()?;
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
        }
        let temp = path.with_extension("toml.tmp");
        std::fs::write(&temp, text)
            .map_err(|err| format!("cannot write {}: {err}", temp.display()))?;
        if let Err(err) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(format!("cannot write {}: {err}", path.display()));
        }
        Ok(())
    }

    /// Reads the session file. A missing file is not an error.
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("cannot read {}: {err}", path.display())),
        };
        if meta.len() > MAX_BYTES {
            return Err(format!(
                "{} is {} bytes, more than the {MAX_BYTES} allowed",
                path.display(),
                meta.len()
            ));
        }
        let text = std::fs::read_to_string(path)
            .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
        Self::from_toml(&text)
            .map(Some)
            .map_err(|err| format!("{}: {err}", path.display()))
    }
}

fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Horizontal => "horizontal",
        Axis::Vertical => "vertical",
    }
}

fn axis_named(name: &str) -> Option<Axis> {
    match name {
        "horizontal" => Some(Axis::Horizontal),
        "vertical" => Some(Axis::Vertical),
        _ => None,
    }
}

fn encode_node(node: &Node, panes: &[PaneId], out: &mut Vec<FileNode>) -> Result<usize, String> {
    match node {
        Node::Leaf(pane) => {
            let index = panes
                .iter()
                .position(|id| id == pane)
                .ok_or_else(|| format!("pane {pane} is in the layout but has no state"))?;
            out.push(FileNode {
                pane: Some(index),
                axis: None,
                ratio: None,
                first: None,
                second: None,
            });
            Ok(out.len() - 1)
        }
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let first = encode_node(first, panes, out)?;
            let second = encode_node(second, panes, out)?;
            out.push(FileNode {
                pane: None,
                axis: Some(axis_name(*axis).to_string()),
                ratio: Some(*ratio),
                first: Some(first),
                second: Some(second),
            });
            Ok(out.len() - 1)
        }
    }
}

fn build_node(
    index: usize,
    nodes: &[FileNode],
    ids: &[PaneId],
    used: &mut [bool],
    seen: &mut [bool],
) -> Result<Node, String> {
    let Some(node) = nodes.get(index) else {
        return Err(format!("layout node {index} does not exist"));
    };
    if used[index] {
        return Err(format!("layout node {index} is used twice"));
    }
    used[index] = true;
    match node.pane {
        Some(pane) => {
            if node.axis.is_some()
                || node.ratio.is_some()
                || node.first.is_some()
                || node.second.is_some()
            {
                return Err(format!("layout node {index} is both a pane and a split"));
            }
            let Some(id) = ids.get(pane).copied() else {
                return Err(format!(
                    "layout node {index} names pane {pane}, which does not exist"
                ));
            };
            if seen[pane] {
                return Err(format!("pane {pane} is used by two layout leaves"));
            }
            seen[pane] = true;
            Ok(Node::Leaf(id))
        }
        None => {
            let axis =
                node.axis.as_deref().and_then(axis_named).ok_or_else(|| {
                    format!("layout node {index} has no horizontal or vertical axis")
                })?;
            let ratio = node
                .ratio
                .ok_or_else(|| format!("layout node {index} has no ratio"))?;
            if !ratio.is_finite() || !(0.1..=0.9).contains(&ratio) {
                return Err(format!(
                    "layout node {index} has ratio {ratio}, outside 0.1 to 0.9"
                ));
            }
            let first = node
                .first
                .ok_or_else(|| format!("layout node {index} has no first child"))?;
            let second = node
                .second
                .ok_or_else(|| format!("layout node {index} has no second child"))?;
            let first = build_node(first, nodes, ids, used, seen)?;
            let second = build_node(second, nodes, ids, used, seen)?;
            Ok(Node::Split {
                axis,
                ratio,
                first: Box::new(first),
                second: Box::new(second),
            })
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSession {
    #[serde(default)]
    active: usize,
    tabs: Vec<FileTab>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTab {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pinned: bool,
    focus: usize,
    root: usize,
    nodes: Vec<FileNode>,
    panes: Vec<FilePane>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileNode {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pane: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    axis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ratio: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FilePane {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scrollback: Vec<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}
