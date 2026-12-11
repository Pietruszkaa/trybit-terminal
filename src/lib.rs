//! TryBit Terminal: a desktop terminal on WezTerm's emulator core.
//!
//! Phase 2 exposes one module. `emulator` is the only place that names an
//! upstream type; see `docs/decisions/0004-emulator-adapter-surface.md`.

pub mod emulator;
pub mod render;
