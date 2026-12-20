//! The Material rules for the shell, in one place.
//!
//! Every colour role, shape, text style, spacing step, motion time and shadow level the
//! egui shell uses comes from here. A screen never writes its own radius, duration or
//! state alpha. The rules are derived from the theme tokens, so the eight built-in themes
//! and any custom theme file keep working without a new token.
//! See `docs/specs/material-ui.md` and ADR 0011.

pub mod elev;
pub mod motion;
pub mod roles;
pub mod shape;
pub mod space;
pub mod type_scale;
