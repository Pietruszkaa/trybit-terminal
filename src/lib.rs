//! TryBit Terminal: a desktop terminal on WezTerm's emulator core.
//!
//! `emulator` is the only place that names an upstream type; see
//! `docs/decisions/0004-emulator-adapter-surface.md`. `mux` is pure layout data, so
//! tabs and splits are tested without a window.

pub mod app;
pub mod clipboard;
pub mod colour;
pub mod config;
pub mod emulator;
pub mod font;
pub mod keys;
pub mod mux;
pub mod pty;
pub mod render;
pub mod session;
pub mod ssh_config;
pub mod stats;
pub mod theme;
pub mod ui;
