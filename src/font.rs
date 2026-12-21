//! The face the program brings with it, and the one the config names by default.
//!
//! A terminal that only draws the face the system happens to have draws a different
//! window on every machine. This one ships one face: LiterationMono Nerd Font Mono, the
//! Liberation Mono outlines with the Nerd Fonts patches (the icons), under the SIL Open
//! Font Licence that is in `LICENSES/liberation-mono-nerd-font.txt`. At startup the font
//! database has only the bundled faces; system fonts are not read, so startup never waits
//! for a machine-wide font scan. System font selection can be added later without making
//! that work block the first frame.

/// The bytes of the bundled face, in the binary.
pub const BUNDLED: &[u8] = include_bytes!("../assets/fonts/LiterationMonoNerdFontMono-Regular.ttf");

/// The family name inside that file, which is what `font_family` names by default.
pub const BUNDLED_FAMILY: &str = "LiterationMono Nerd Font Mono";

/// The regular cut of Roboto, the egui shell's UI face, under the Apache 2.0 licence in
/// `LICENSES/roboto.txt`.
pub const ROBOTO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");
/// The medium cut of Roboto, for titles, labels and buttons.
pub const ROBOTO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Roboto-Medium.ttf");
/// The UI family name the shell reports as its face.
pub const ROBOTO_FAMILY: &str = "Roboto";

/// What the config asks the font layer for: the family and weight of normal text, and the
/// family and weight of bold text. Tabby names the same four things, so a config that
/// comes from it needs no translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    pub family: String,
    /// 100 to 900, as Tabby's font weight.
    pub weight: u16,
    /// Empty means the normal family, as Tabby's bold font weight is the same family.
    pub bold_family: String,
    pub bold_weight: u16,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            family: BUNDLED_FAMILY.to_string(),
            weight: 400,
            bold_family: String::new(),
            bold_weight: 700,
        }
    }
}

impl Fonts {
    /// The family bold text is drawn in: the one named for it, else the normal one.
    pub fn bold_family(&self) -> &str {
        let bold = self.bold_family.trim();
        if bold.is_empty() {
            &self.family
        } else {
            bold
        }
    }
}

/// The face the database has for `family` at `weight`, with the spelling the database
/// uses. A name that is not there exactly is tried with its case and spacing ignored:
/// the family inside a file is often `LiterationMono Nerd Font Mono` while a settings
/// page shows `Literation Mono Nerd Font Mono`, and a family that silently falls back
/// looks like a font setting that does nothing.
pub fn face_for(db: &fontdb::Database, family: &str, weight: u16) -> Option<(fontdb::ID, String)> {
    let family = family.trim();
    if family.is_empty() {
        return None;
    }
    let weight = fontdb::Weight(weight.clamp(1, 1000));
    let mut spellings = vec![family.to_string()];
    if let Some(other) = spelled_like(db, family) {
        if other != family {
            spellings.push(other);
        }
    }
    for name in spellings {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(&name)],
            weight,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        if let Some(id) = db.query(&query) {
            return Some((id, name));
        }
    }
    None
}

/// The family name in the database that `family` means when only case and spacing differ.
fn spelled_like(db: &fontdb::Database, family: &str) -> Option<String> {
    let wanted = normalised(family);
    db.faces()
        .flat_map(|face| face.families.iter())
        .map(|(name, _)| name.clone())
        .find(|name| normalised(name) == wanted)
}

/// A family name with case, spaces, hyphens and underscores taken out, so two spellings
/// of one family compare equal.
fn normalised(name: &str) -> String {
    name.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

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

/// Every family in the database, sorted, for the settings panel's font chooser. The
/// bundled face is in the database too, so it is always offered. The shell shares the
/// grid's database. For now this list holds only the bundled families; system families
/// are not loaded at startup.
pub fn families_in(db: &fontdb::Database) -> Vec<String> {
    let mut names: Vec<String> = db
        .faces()
        .flat_map(|face| face.families.iter())
        .map(|(name, _)| name.clone())
        .collect();
    names.sort_by_cached_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// A font database with only the bundled face. Every part of the window asks this, so
/// the grid and the shell cannot end up with two different faces. Reading the system
/// font directories takes about 50 ms on this machine, so startup does not do it; until
/// system font switching is added, a config that names a system family falls back to the
/// bundled face.
pub fn database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    // Keep the bundled face as the static slice instead of copying 2.8 MB into the
    // database; the atlas and the shell read it from the binary.
    db.load_font_source(fontdb::Source::Binary(std::sync::Arc::new(BUNDLED)));
    db
}
