//! The face the program brings with it, and the one the config names by default.
//!
//! A terminal that only draws the face the system happens to have draws a different
//! window on every machine. This one ships one face: LiterationMono Nerd Font Mono, the
//! Liberation Mono outlines with the Nerd Fonts patches (the icons), under the SIL Open
//! Font Licence that is in `LICENSES/liberation-mono-nerd-font.txt`. It is put into the
//! font database beside the system's faces, so it wins by name and still falls back to
//! them for a character it does not have.

/// The bytes of the bundled face, in the binary.
pub const BUNDLED: &[u8] = include_bytes!("../assets/fonts/LiterationMonoNerdFontMono-Regular.ttf");

/// The family name inside that file, which is what `font_family` names by default.
pub const BUNDLED_FAMILY: &str = "LiterationMono Nerd Font Mono";

/// Whether a config family names the bundle, or names nothing: both mean this face.
pub fn is_bundled(family: &str) -> bool {
    let family = family.trim();
    family.is_empty() || family.eq_ignore_ascii_case(BUNDLED_FAMILY)
}

/// The face inside the binary, found by its source rather than by its name. A machine may
/// keep another copy of the same family on its disk (a bold, an italic, a different cut),
/// and the database may hand that one over: a terminal in italic is not a font the config
/// asked for.
pub fn bundled_face(db: &fontdb::Database) -> Option<fontdb::ID> {
    db.faces()
        .find(|face| {
            matches!(face.source, fontdb::Source::Binary(_))
                && face.style == fontdb::Style::Normal
                && face.weight == fontdb::Weight::NORMAL
                && face.families.iter().any(|(name, _)| name == BUNDLED_FAMILY)
        })
        .map(|face| face.id)
}

/// A font database with the system's faces and the bundled one. Every part of the window
/// asks this, so the grid and the shell cannot end up with two different faces.
pub fn database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    db.load_font_data(BUNDLED.to_vec());
    db
}
