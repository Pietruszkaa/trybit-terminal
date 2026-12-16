//! Tabs and the split tree: pure data, no window, so the layout can be tested
//! without a display.
//!
//! A tab holds a tree of panes. A split divides its area between two children and
//! spends one cell on the divider between them. The tree is the only place the
//! layout lives; the window asks it for rectangles and draws what it is given.

/// One pane in a tab. The number is handed out by the caller and never reused.
pub type PaneId = u64;

/// Which way a split divides its area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Two panes side by side, with a column between them.
    Horizontal,
    /// Two panes one above the other, with a row between them.
    Vertical,
}

/// A direction to move the focus in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// The side of the focused pane a new split goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    /// The axis the split runs across: left and right sit side by side, up and down
    /// stack.
    pub fn axis(self) -> Axis {
        match self {
            Side::Left | Side::Right => Axis::Horizontal,
            Side::Up | Side::Down => Axis::Vertical,
        }
    }

    /// True when the new pane is the first of the two: left of or above the old one.
    fn new_first(self) -> bool {
        matches!(self, Side::Left | Side::Up)
    }
}

/// A rectangle of cells. `x` and `y` are the top left cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    pub fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn centre(self) -> (i32, i32) {
        (
            i32::from(self.x) + i32::from(self.width) / 2,
            i32::from(self.y) + i32::from(self.height) / 2,
        )
    }
}

/// One node of a tab's split tree.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Leaf(PaneId),
    Split {
        axis: Axis,
        /// The share of the area the first child gets, between 0.1 and 0.9.
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    fn first_leaf(&self) -> PaneId {
        match self {
            Node::Leaf(id) => *id,
            Node::Split { first, .. } => first.first_leaf(),
        }
    }

    fn contains(&self, pane: PaneId) -> bool {
        match self {
            Node::Leaf(id) => *id == pane,
            Node::Split { first, second, .. } => first.contains(pane) || second.contains(pane),
        }
    }

    fn leaves(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { first, second, .. } => {
                first.leaves(out);
                second.leaves(out);
            }
        }
    }

    fn rects(&self, area: Rect, out: &mut Vec<(PaneId, Rect)>) {
        match self {
            Node::Leaf(id) => out.push((*id, area)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (a, b) = divide(area, *axis, *ratio);
                first.rects(a, out);
                second.rects(b, out);
            }
        }
    }

    /// Removes `pane`, returning the node that takes its place.
    fn remove(self, pane: PaneId) -> Option<Node> {
        match self {
            Node::Leaf(id) if id == pane => None,
            Node::Leaf(id) => Some(Node::Leaf(id)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => match (first.remove(pane), second.remove(pane)) {
                (None, None) => None,
                (None, Some(kept)) => Some(kept),
                (Some(kept), None) => Some(kept),
                (Some(first), Some(second)) => Some(Node::Split {
                    axis,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
            },
        }
    }

    /// Changes the ratio of the split that holds `pane`. Returns whether it found one.
    fn resize(&mut self, pane: PaneId, delta: f32) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Split {
                ratio,
                first,
                second,
                ..
            } => {
                if first.contains(pane) && !matches!(**first, Node::Leaf(_)) {
                    return first.resize(pane, delta);
                }
                if second.contains(pane) && !matches!(**second, Node::Leaf(_)) {
                    return second.resize(pane, delta);
                }
                if first.contains(pane) || second.contains(pane) {
                    *ratio = (*ratio + delta).clamp(0.1, 0.9);
                    return true;
                }
                false
            }
        }
    }
}

/// One tab: a split tree and the pane that has the focus.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub root: Node,
    pub focus: PaneId,
}

impl Tab {
    fn new(pane: PaneId) -> Self {
        Self {
            root: Node::Leaf(pane),
            focus: pane,
        }
    }

    pub fn panes(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.root.leaves(&mut out);
        out
    }

    pub fn rects(&self, area: Rect) -> Vec<(PaneId, Rect)> {
        let mut out = Vec::new();
        self.root.rects(area, &mut out);
        out
    }
}

/// What closing the focused pane did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    /// The pane went, and the tab still has panes.
    Pane(PaneId),
    /// The tab went, and another tab took the focus.
    Tab(usize),
    /// This was the last pane of the last tab. The window should close.
    Window,
}

/// The tabs of one window.
#[derive(Debug, Clone)]
pub struct Mux {
    tabs: Vec<Tab>,
    active: usize,
    next: PaneId,
}

impl Mux {
    /// A window with one tab and one pane.
    pub fn new(first: PaneId) -> Self {
        Self {
            tabs: vec![Tab::new(first)],
            active: 0,
            next: first + 1,
        }
    }

    /// Hands out the next pane number.
    pub fn next_pane(&mut self) -> PaneId {
        let id = self.next;
        self.next += 1;
        id
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active(&self) -> usize {
        self.active
    }

    pub fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn focused(&self) -> PaneId {
        self.active_tab().focus
    }

    /// Every pane of the active tab, in tree order.
    pub fn panes(&self) -> Vec<PaneId> {
        self.active_tab().panes()
    }

    /// Adds a tab with one pane and selects it.
    pub fn new_tab(&mut self, pane: PaneId) -> usize {
        self.tabs.push(Tab::new(pane));
        self.active = self.tabs.len() - 1;
        self.active
    }

    /// Splits the focused pane and focuses the new one. The new pane goes after the old
    /// one: on the right for a horizontal split, below for a vertical one.
    pub fn split(&mut self, pane: PaneId, axis: Axis) -> Result<(), String> {
        let side = match axis {
            Axis::Horizontal => Side::Right,
            Axis::Vertical => Side::Down,
        };
        self.split_side(pane, side)
    }

    /// Splits the focused pane and puts the new pane on `side` of it; the new pane takes
    /// the focus.
    pub fn split_side(&mut self, pane: PaneId, side: Side) -> Result<(), String> {
        let tab = &mut self.tabs[self.active];
        let target = tab.focus;
        let node = std::mem::replace(&mut tab.root, Node::Leaf(target));
        tab.root = insert_split(node, target, pane, side)
            .ok_or_else(|| format!("pane {target} is not in this tab"))?;
        tab.focus = pane;
        Ok(())
    }

    /// Gives the focus to `pane` when the active tab holds it, and answers whether the
    /// focus moved.
    pub fn focus_pane(&mut self, pane: PaneId) -> bool {
        let tab = &mut self.tabs[self.active];
        if tab.focus == pane || !tab.root.contains(pane) {
            return false;
        }
        tab.focus = pane;
        true
    }

    /// Closes the focused pane, unless it is the last pane of the last tab.
    pub fn close_focused(&mut self) -> Close {
        let target = self.focused();
        self.close_pane(target).unwrap_or(Close::Window)
    }

    /// Closes `pane`, wherever it is, and moves the focus if it had it.
    ///
    /// Returns `None` when no tab holds that pane, and `Close::Window` when it was
    /// the last pane of the last tab: the caller closes the window, and the tree is
    /// left as it was.
    pub fn close_pane(&mut self, pane: PaneId) -> Option<Close> {
        let index = self.tabs.iter().position(|tab| tab.root.contains(pane))?;
        let tab = &mut self.tabs[index];
        if tab.panes().len() == 1 {
            if self.tabs.len() == 1 {
                return Some(Close::Window);
            }
            let had_focus = index == self.active;
            self.tabs.remove(index);
            if index < self.active || had_focus {
                self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
            }
            return Some(Close::Tab(index));
        }
        let node = std::mem::replace(&mut tab.root, Node::Leaf(pane));
        tab.root = node.remove(pane).unwrap_or(Node::Leaf(pane));
        if tab.focus == pane {
            tab.focus = tab.root.first_leaf();
        }
        Some(Close::Pane(pane))
    }

    /// Moves the focus to the next pane of the tab, wrapping around.
    pub fn focus_next(&mut self) {
        let tab = &mut self.tabs[self.active];
        let panes = tab.panes();
        if let Some(index) = panes.iter().position(|pane| *pane == tab.focus) {
            tab.focus = panes[(index + 1) % panes.len()];
        }
    }

    /// Moves the focus to the previous pane of the tab, wrapping around.
    pub fn focus_previous(&mut self) {
        let tab = &mut self.tabs[self.active];
        let panes = tab.panes();
        if let Some(index) = panes.iter().position(|pane| *pane == tab.focus) {
            tab.focus = panes[(index + panes.len() - 1) % panes.len()];
        }
    }

    /// Moves the focus to the nearest pane in `direction`, if there is one.
    pub fn focus_direction(&mut self, direction: Direction, area: Rect) -> bool {
        let tab = &self.tabs[self.active];
        let rects = tab.rects(area);
        let Some((_, from)) = rects.iter().find(|(pane, _)| *pane == tab.focus) else {
            return false;
        };
        let (fx, fy) = from.centre();
        let mut best: Option<(i32, PaneId)> = None;
        for (pane, rect) in &rects {
            if *pane == tab.focus {
                continue;
            }
            let (x, y) = rect.centre();
            let (dx, dy) = (x - fx, y - fy);
            let ahead = match direction {
                Direction::Left => dx < 0 && dy.abs() <= from.height as i32,
                Direction::Right => dx > 0 && dy.abs() <= from.height as i32,
                Direction::Up => dy < 0 && dx.abs() <= from.width as i32,
                Direction::Down => dy > 0 && dx.abs() <= from.width as i32,
            };
            if !ahead {
                continue;
            }
            let distance = dx.abs() + dy.abs();
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, *pane));
            }
        }
        match best {
            Some((_, pane)) => {
                self.tabs[self.active].focus = pane;
                true
            }
            None => false,
        }
    }

    /// Grows or shrinks the split that holds the focused pane.
    pub fn resize_focused(&mut self, delta: f32) -> bool {
        let tab = &mut self.tabs[self.active];
        let focus = tab.focus;
        tab.root.resize(focus, delta)
    }

    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active = index;
            true
        } else {
            false
        }
    }

    pub fn next_tab(&mut self) {
        self.active = (self.active + 1) % self.tabs.len();
    }

    pub fn previous_tab(&mut self) {
        self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
    }
}

fn insert_split(node: Node, target: PaneId, pane: PaneId, side: Side) -> Option<Node> {
    match node {
        Node::Leaf(id) if id == target => {
            // The tree's first child is the left or upper pane.
            let (first, second) = if side.new_first() {
                (pane, id)
            } else {
                (id, pane)
            };
            Some(Node::Split {
                axis: side.axis(),
                ratio: 0.5,
                first: Box::new(Node::Leaf(first)),
                second: Box::new(Node::Leaf(second)),
            })
        }
        Node::Leaf(id) => Some(Node::Leaf(id)),
        Node::Split {
            axis: split_axis,
            ratio,
            first,
            second,
        } => {
            if first.contains(target) {
                Some(Node::Split {
                    axis: split_axis,
                    ratio,
                    first: Box::new(insert_split(*first, target, pane, side)?),
                    second,
                })
            } else if second.contains(target) {
                Some(Node::Split {
                    axis: split_axis,
                    ratio,
                    first,
                    second: Box::new(insert_split(*second, target, pane, side)?),
                })
            } else {
                None
            }
        }
    }
}

/// Divides `area` into two, spending one cell on the divider.
fn divide(area: Rect, axis: Axis, ratio: f32) -> (Rect, Rect) {
    match axis {
        Axis::Horizontal => {
            let usable = area.width.saturating_sub(1);
            let first = ((f32::from(usable) * ratio).round() as u16).clamp(1, usable.max(1));
            (
                Rect::new(area.x, area.y, first, area.height),
                Rect::new(
                    area.x + first + 1,
                    area.y,
                    usable.saturating_sub(first),
                    area.height,
                ),
            )
        }
        Axis::Vertical => {
            let usable = area.height.saturating_sub(1);
            let first = ((f32::from(usable) * ratio).round() as u16).clamp(1, usable.max(1));
            (
                Rect::new(area.x, area.y, area.width, first),
                Rect::new(
                    area.x,
                    area.y + first + 1,
                    area.width,
                    usable.saturating_sub(first),
                ),
            )
        }
    }
}
