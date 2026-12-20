//! The shell's shared controls, built on the Material rules.
//!
//! Every control takes its colours, shape, type and motion from `material` and paints the
//! same states: enabled, hovered, focused, pressed, selected and disabled. A screen adds a
//! control and reads its `Response`; it does not write its own colours or focus ring.
//! The design is `docs/specs/material-ui.md`; the phase plan is
//! `docs/specs/material-ui-plan.md`.

pub mod button;
pub mod choice;
pub mod field;
pub mod frame;
pub mod paint;
pub mod row;
pub mod snackbar;
pub mod state;

pub use button::{Button, IconButton, Kind as ButtonKind};
pub use choice::{select, Segmented, Switch};
pub use field::{text_field, Slider};
pub use row::NavItem;
pub use snackbar::Snackbar;
pub use state::Look;
