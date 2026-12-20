//! Glyph atlas: characters rasterised on demand from the system font, with a fallback
//! chain for the ones the first face does not have.
//!
//! One box per character holds the glyph plus padding, so the renderer can draw a box
//! per cell without asking the rasteriser for placements at frame time. A character is
//! rasterised the first time the screen shows it; the atlas grows by whole rows when it
//! fills. The grid is 16 boxes wide, and box 0 is solid white for backgrounds, underlines
//! and the cursor.
//!
//! The fallback chain matters for text the monospace face lacks: CJK, Cyrillic, box
//! drawing, arrows, symbols. For each such character the atlas asks the faces the system
//! has, monospaced first, for one that has the glyph, and rasterises from that face. A
//! glyph wider than the cell is drawn smaller so it stays inside its box. Colour fonts
//! are not drawn: only outline glyphs are used here.
//!
//! Italic text uses its own rasterisation, slanted by `ITALIC_DEGREES`. Bold text is
//! rasterised from the face the config names for it, so a family with a real bold cut
//! shows that cut. A weight the chosen face does not have is taken from the font's
//! weight axis when it has one, else the outline is thickened to the asked weight.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Transform};
use swash::FontRef;

use crate::font::Fonts;

/// One glyph of one style. Bold is a style of its own, not a tint: a bold cell is
/// rasterised from the bold face, so its shapes are the ones its family drew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub ch: char,
    pub italic: bool,
    pub bold: bool,
}

impl GlyphKey {
    /// The upright, normal-weight glyph of `ch`.
    pub fn plain(ch: char) -> Self {
        Self {
            ch,
            italic: false,
            bold: false,
        }
    }
}

/// A character and its italic flag is the upright, normal-weight glyph: the key most
/// callers want, and the one the tests read.
impl From<(char, bool)> for GlyphKey {
    fn from((ch, italic): (char, bool)) -> Self {
        Self {
            ch,
            italic,
            bold: false,
        }
    }
}

impl From<char> for GlyphKey {
    fn from(ch: char) -> Self {
        Self::plain(ch)
    }
}

/// A borrowed setting is copied for the builder, which owns it.
impl From<&Fonts> for Fonts {
    fn from(fonts: &Fonts) -> Self {
        fonts.clone()
    }
}

/// A family name alone is that family at the default weights.
impl From<&str> for Fonts {
    fn from(family: &str) -> Self {
        Self {
            family: family.to_string(),
            ..Self::default()
        }
    }
}

const COLUMNS: u32 = 16;
const PAD: u32 = 4;
/// How far the top of a slanted glyph leans from the bottom, in degrees.
const ITALIC_DEGREES: f32 = 14.0;
/// How far each 100 of weight above the face's own cut thickens the outline, as a
/// share of the font size.
const EMBOLDEN_PER_WEIGHT: f32 = 0.0001;
/// Rows added when the atlas is full.
const GROW_ROWS: u32 = 8;
/// How many faces the chain tries for one character.
const MAX_FACES: usize = 4096;
/// How many faces that answered are tried first next time, after the primary face. A
/// system with 2,000 faces costs a file read per face to answer for one character, so
/// the faces that worked are asked before the rest; without this, each new CJK
/// character pays the whole scan.
const RECENT_FACES: usize = 8;
/// How long one frame may spend on new characters. Rasterising a glyph and asking the
/// chain cost about a millisecond each on a machine with thousands of faces, so a screen
/// of new text is drawn over several frames instead of stalling one.
pub const FRAME_BUDGET: Duration = Duration::from_millis(3);
/// The most new characters one frame adds, so even cheap glyphs cannot flood a frame.
const NEW_PER_CALL: usize = 16;
/// The most faces the chain asks for one character in one frame. The rest of the scan
/// resumes on the next frame.
const SCAN_PER_CALL: usize = 128;
/// Font data kept in memory for the faces in use. Reading a 26 MB CJK collection again
/// for every new character is most of the time a screen of new text takes, so the data of
/// the faces that answered is kept. The limit is the memory the cache may hold in total,
/// the number of faces it keeps, and the size of one face: a face bigger than that is
/// used but not kept, so one huge collection cannot use the whole allowance.
pub const CACHE_BYTES: usize = 64 << 20;
pub const CACHE_FACES: usize = 4;
pub const CACHE_FACE_BYTES: usize = 32 << 20;
/// The most bytes one copy step moves, so even a fast disk cannot flood a frame. Reading
/// an 18 MB collection takes about ten milliseconds, so it comes in pieces spread over
/// the frames that follow: no frame goes over the display period.
const FILL_CHUNK: usize = 1 << 20;
/// The most boxes the atlas may hold: 16 columns by 4,096 rows.
const MAX_GLYPHS: u32 = COLUMNS * 4096;

pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub cell_w: u32,
    pub cell_h: u32,
    pub box_w: u32,
    pub box_h: u32,
    pub pad: u32,
    pub font_name: String,
    /// The primary face as a sentence: its family, its cut, and where it came from. A
    /// family can be regular on one machine and italic on the next, so a log line says
    /// which cut is on the screen.
    pub face: String,
    /// Moves whenever the pixels change. The painter uploads the texture again when it
    /// differs from the generation it last uploaded.
    pub generation: u64,
    /// The box each character sits in and the face that drew it. The texture rectangle
    /// is worked out when it is asked for, because the atlas grows and every rectangle
    /// would go stale.
    slots: HashMap<GlyphKey, Slot>,
    /// Characters no face can draw, so the chain is not asked twice.
    missing: HashSet<GlyphKey>,
    /// ASCII lookups: most of a terminal screen is ASCII, and a direct table skips
    /// hashing every cell on every frame. Indexed by character and style.
    fast_slots: [Option<Slot>; 128 * 4],
    fast_missing: [bool; 128 * 4],
    /// A character whose face scan ran out of budget, and the face index to resume at.
    scanning: Option<(GlyphKey, usize)>,
    /// The bold face as a sentence, for the log: `None` means the family has no bold cut
    /// and bold text is drawn as the normal glyph twice.
    pub bold_face: Option<String>,
    /// True when the last `ensure` left work for the next frame.
    pending: bool,
    faces: Chain,
    font_size: f32,
    ascent: f32,
    rows: u32,
    glyphs: u32,
}

impl Atlas {
    /// The slot for one glyph, using the ASCII table when it applies.
    fn slot(&self, key: GlyphKey) -> Option<Slot> {
        match fast_index(key) {
            Some(index) => self.fast_slots[index],
            None => self.slots.get(&key).copied(),
        }
    }

    /// The texture rectangle for one glyph, or `None` when no face has it.
    pub fn uv(&self, key: impl Into<GlyphKey>) -> Option<[f32; 4]> {
        self.slot(key.into())
            .map(|slot| box_uv(slot.index, self.width, self.height, self.box_w, self.box_h))
    }

    /// The font database behind this atlas, shared with the shell's faces.
    pub fn database(&self) -> &fontdb::Database {
        self.faces.database()
    }

    /// The centre of the solid white box, for backgrounds, underlines and the cursor.
    pub fn solid_uv(&self) -> [f32; 2] {
        [
            (self.box_w as f32 / 2.0) / self.width as f32,
            (self.box_h as f32 / 2.0) / self.height as f32,
        ]
    }

    /// How many boxes are in use, the solid one included.
    pub fn glyphs(&self) -> u32 {
        self.glyphs
    }

    /// How many faces the chain may ask, the primary one included.
    pub fn face_count(&self) -> usize {
        self.faces.face_count()
    }

    /// Which face in the chain has `ch`: 0 is the primary, above 0 is a fallback.
    pub fn resolved_face(&mut self, ch: char) -> Option<usize> {
        self.faces.first_with(ch)
    }

    /// The bytes of font data the cache holds. Reading a face again for every character
    /// is the slow part, so the faces in use are kept up to a limit.
    pub fn cached_bytes(&self) -> usize {
        self.faces.cached_bytes()
    }

    /// How many faces the cache holds, copied in or still being copied.
    pub fn cached_faces(&self) -> usize {
        self.faces.cached_faces()
    }

    /// How many faces the cache has copied in full. A face is used only once it is here.
    pub fn cached_ready(&self) -> usize {
        self.faces.ready_faces()
    }

    /// True while a face is still being copied into the cache.
    pub fn filling_cache(&self) -> bool {
        self.faces.filling()
    }

    /// How many times a face was read from the system. The faces in use are kept, so this
    /// stays low however many characters are drawn.
    pub fn face_reads(&self) -> u64 {
        self.faces.reads()
    }

    /// True when the last `ensure` left characters for the next frame. The caller draws
    /// what it has and asks for another frame.
    pub fn pending(&self) -> bool {
        self.pending
    }

    /// Which face drew a glyph, once the atlas has it.
    pub fn drawn_by(&self, key: impl Into<GlyphKey>) -> Option<usize> {
        self.slot(key.into()).map(|slot| slot.face)
    }

    /// `fonts` is what the config asks for; a family it does not name, or one the system
    /// does not have, falls back to the bundled face and then to the monospace face.
    /// Nothing is rasterised here: the first `ensure` call does that, once the screen says
    /// which characters matter.
    pub fn build(font_size: f32, fonts: impl Into<Fonts>) -> Result<Self, String> {
        let fonts = fonts.into();
        let (faces, name) = Chain::load(&fonts)?;
        let description = faces.description.clone();
        let bold_face = faces.bold_face.clone();
        let primary = faces.candidates[0];
        let (data, index) = faces
            .db
            .with_face_data(primary, |data, index| (data.to_vec(), index))
            .ok_or_else(|| "cannot read the font data".to_string())?;
        let font = FontRef::from_index(&data, index as usize)
            .ok_or_else(|| "cannot parse the font".to_string())?;

        let metrics = font.metrics(&[]);
        let units = metrics.units_per_em.max(1) as f32;
        let scale = font_size / units;
        let ascent = metrics.ascent * scale;
        let charmap = font.charmap();
        let advance = font.glyph_metrics(&[]).advance_width(charmap.map('M')) * scale;

        let cell_w = advance.ceil().max(1.0) as u32;
        // The cell is the face's own line box: the ascent and the descent it declares, and
        // the gap it asks between lines. A made-up multiplier puts the lines further apart
        // than the face was drawn for, and the text then looks like another face.
        // Swash gives the descent as a distance below the baseline, and a face that
        // declares it the other way is squared here, so the cell is never too short.
        let line = metrics.ascent + metrics.descent.abs() + metrics.leading;
        let cell_h = (line * scale).ceil().max(font_size).max(1.0) as u32;
        let box_w = cell_w + 2 * PAD;
        let box_h = cell_h + 2 * PAD;
        let width = COLUMNS * box_w;
        let height = box_h;
        let mut data = vec![0u8; (width * height * 4) as usize];
        // Box 0 is the solid white one, and only box 0: opaque, so a tinted quad lands on
        // the colour. The other boxes in the row stay empty until a glyph goes in them.
        for y in 0..box_h {
            for x in 0..box_w {
                let idx = ((y * width + x) * 4) as usize;
                data[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }

        Ok(Self {
            width,
            height,
            data,
            cell_w,
            cell_h,
            box_w,
            box_h,
            pad: PAD,
            font_name: name,
            face: description,
            generation: 1,
            slots: HashMap::new(),
            missing: HashSet::new(),
            fast_slots: [None; 128 * 4],
            fast_missing: [false; 128 * 4],
            scanning: None,
            bold_face,
            pending: false,
            faces,
            font_size,
            ascent,
            rows: 1,
            glyphs: 1,
        })
    }

    /// Rasterises characters the atlas does not have yet, within one frame's budget.
    ///
    /// A screen of new text can hold two thousand characters, and each one costs a face
    /// scan and a rasterisation. So the work is metered: at most `NEW_PER_CALL` glyphs
    /// and `FRAME_BUDGET` of a frame. When the budget runs out the rest waits for the
    /// next frame, and `pending` says so. Returns true when the pixels changed.
    pub fn ensure<I>(&mut self, cells: I) -> bool
    where
        I: IntoIterator,
        I::Item: Into<GlyphKey>,
    {
        self.pending = false;
        let deadline = Instant::now() + FRAME_BUDGET;
        let mut changed = false;
        let mut added = 0;

        let mut queued = HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        let scanning = self.scanning.map(|(key, _)| key);
        for key in cells {
            let key = key.into();
            let known = match fast_index(key) {
                Some(index) => self.fast_slots[index].is_some() || self.fast_missing[index],
                None => self.slots.contains_key(&key) || self.missing.contains(&key),
            };
            if Some(key) == scanning || known {
                continue;
            }
            if queued.insert(key) {
                queue.push_back(key);
            }
        }

        // Work through the queue while the frame has budget: a character whose scan was
        // cut short is finished first, then the new ones. The copy of a kept face comes in
        // pieces of the same budget, so a big collection never lands in one frame.
        while added < NEW_PER_CALL && Instant::now() < deadline {
            self.faces.fill(deadline);
            let (key, from) = match self.scanning.take() {
                Some(item) => item,
                None => match queue.pop_front() {
                    Some(item) => (item, 0),
                    None => break,
                },
            };
            match self.step(key, from, deadline) {
                Step::Drawn => {
                    changed = true;
                    added += 1;
                }
                Step::Missing => {
                    if let Some(index) = fast_index(key) {
                        self.fast_missing[index] = true;
                    } else {
                        self.missing.insert(key);
                    }
                }
                Step::More(next) => self.scanning = Some((key, next)),
            }
        }
        self.pending = self.scanning.is_some() || !queue.is_empty() || self.faces.filling();
        changed
    }

    /// Looks for a face for one glyph, from face `from` onwards, until `deadline`.
    fn step(&mut self, key: GlyphKey, from: usize, deadline: Instant) -> Step {
        let total = self.faces.face_count();
        let mut start = from;

        if from == 0 {
            // Bold text is asked of the bold face first: the family's own bold cut is the
            // shape a reader expects, and the rest of the chain is only a fallback.
            if key.bold {
                if let Some(index) = self.faces.bold {
                    if let Some(step) = self.draw(key, index) {
                        return step;
                    }
                }
            }
            // The primary face is always asked before any other. Asking the face that
            // answered last first drew a letter in a fallback face, because an icon from
            // that face had put it at the front: one letter of a line came out in another
            // font, and stayed that way for as long as the atlas lived.
            match self.draw(key, 0) {
                Some(step) => return step,
                None => start = 1,
            }
            // Then the faces that answered before, so a screen of one script is found
            // in a short list instead of the whole chain for each character.
            match self.faces.recent_face(key.ch, deadline) {
                Ok(Some(index)) => match self.draw(key, index) {
                    Some(step) => return step,
                    None => start = index + 1,
                },
                Ok(None) => {}
                // The frame ran out of time inside the short list. It is asked again
                // from the start next frame, so no face is passed over.
                Err(()) => return Step::More(0),
            }
        }

        let end = (start + SCAN_PER_CALL).min(total);
        loop {
            match self.faces.scan(key.ch, start, end, deadline) {
                Ok(Some(index)) => match self.draw(key, index) {
                    Some(step) => return step,
                    None => {
                        start = index + 1;
                        if start >= end {
                            break;
                        }
                    }
                },
                Ok(None) => break,
                Err(next) => return Step::More(next),
            }
        }
        if end < total {
            Step::More(end)
        } else {
            Step::Missing
        }
    }

    /// Draws one face's glyph for `key`. `None` when the face has the character but cannot
    /// draw it, because a glyph with no outline (a colour emoji, for one) is skipped and
    /// the next face is asked.
    fn draw(&mut self, key: GlyphKey, index: usize) -> Option<Step> {
        let id = self.faces.id(index);
        let weight = if key.bold {
            self.faces.bold_weight
        } else {
            self.faces.weight
        };
        let glyph =
            self.faces
                .render(id, key.ch, self.font_size, key.italic, self.box_w, weight)?;
        if self.place(key, index, glyph) {
            Some(Step::Drawn)
        } else {
            // The atlas is full, so nothing more can be drawn.
            Some(Step::Missing)
        }
    }

    /// Puts a rasterised glyph into the next free box and remembers where it is. False
    /// when the atlas is full and the glyph did not fit.
    fn place(&mut self, key: GlyphKey, face: usize, glyph: Glyph) -> bool {
        if self.glyphs >= MAX_GLYPHS {
            return false;
        }
        let slot = self.glyphs;
        let row = slot / COLUMNS;
        if row >= self.rows {
            self.grow(row + 1);
        }
        let ox = (slot % COLUMNS) * self.box_w;
        let oy = row * self.box_h;
        let px = PAD as i32 + glyph.left;
        let py = PAD as i32 + self.ascent.round() as i32 - glyph.top;
        blit(
            &mut self.data,
            self.width,
            self.height,
            ox,
            oy,
            self.box_w,
            self.box_h,
            px,
            py,
            glyph.width,
            glyph.height,
            &glyph.data,
        );
        let placed = Slot { index: slot, face };
        if let Some(index) = fast_index(key) {
            self.fast_slots[index] = Some(placed);
        } else {
            self.slots.insert(key, placed);
        }
        self.glyphs += 1;
        self.generation += 1;
        true
    }

    /// Adds rows until the atlas holds `rows` rows, keeping what it has. The boxes do
    /// not move, and the rectangles are worked out from the current size, so nothing
    /// needs to be recomputed here.
    fn grow(&mut self, rows: u32) {
        let rows = rows + GROW_ROWS;
        let height = rows * self.box_h;
        let mut data = vec![0u8; (self.width * height * 4) as usize];
        let old = (self.width * self.height * 4) as usize;
        data[..old].copy_from_slice(&self.data[..old]);
        self.data = data;
        self.height = height;
        self.rows = rows;
        self.generation += 1;
    }
}

/// The table index of an ASCII glyph, or `None` for other characters.
fn fast_index(key: GlyphKey) -> Option<usize> {
    if !key.ch.is_ascii() {
        return None;
    }
    Some(key.ch as usize * 4 + usize::from(key.italic) * 2 + usize::from(key.bold))
}

/// Where a character lives in the atlas, and which face drew it.
#[derive(Clone, Copy)]
struct Slot {
    /// The box number, counted in boxes.
    index: u32,
    /// The face in the chain, so a test can see the chain at work.
    face: usize,
}

/// A glyph as pixels, ready to blit. The rasteriser's image borrows its scaler, so the
/// pixels are copied out before the face data is released.
struct Glyph {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    data: Vec<u8>,
}

/// What one step of the chain found for a character.
enum Step {
    /// A face drew it and the box is in the atlas.
    Drawn,
    /// Every face was asked and none has an outline glyph.
    Missing,
    /// The scan chunk ended; resume at this face index next frame.
    More(usize),
}

/// The system faces, and which one has a glyph for a character.
struct Chain {
    db: fontdb::Database,
    /// The primary face first, then the monospaced faces, then the rest.
    candidates: Vec<fontdb::ID>,
    /// The faces that most recently had an answer, tried after the primary face.
    recent: Vec<usize>,
    /// The primary face's bytes, kept for the whole life of the atlas. It is asked for
    /// every new character, and the face the window draws with is the one that must not
    /// be read from the disk again for each of them.
    primary: Option<(Vec<u8>, u32)>,
    /// The data of the faces in use, so a character is not read from disk again.
    cache: Vec<Cached>,
    /// The bytes the cache holds now, kept with the cache so the limit is never guessed.
    cached_bytes: usize,
    /// The primary face as a sentence, for the log.
    description: String,
    /// The bold face's place in `candidates`, when the family has one.
    bold: Option<usize>,
    /// The bold face as a sentence, for the log.
    bold_face: Option<String>,
    /// The weight normal text asks for, and the weight bold text asks for.
    weight: u16,
    bold_weight: u16,
    /// Moves on every lookup, to say which face was used least recently.
    clock: u64,
    /// How many times a face had to be read from the system, which is the slow part.
    reads: u64,
}

/// The data of one face, kept for the characters that will come next. It is copied in
/// over several frames, and used only once all of it is in.
struct Cached {
    id: fontdb::ID,
    /// The bytes copied in so far: it grows one piece at a time, so a big collection is
    /// never zeroed in one frame.
    data: Vec<u8>,
    /// How many bytes the face holds.
    len: usize,
    /// How many bytes are copied in so far. A face with less than all of them is not used.
    filled: usize,
    /// Which face inside the file, for a collection that holds several.
    index: u32,
    /// The lookup number that last used this face.
    used: u64,
    /// Where the bytes come from, kept so the rest can be copied in later frames.
    source: fontdb::Source,
}

/// What a face is, for the log: the family, the cut, and where it came from.
fn describe(db: &fontdb::Database, id: fontdb::ID) -> String {
    let Some(face) = db.face(id) else {
        return "an unknown face".to_string();
    };
    let name = face
        .families
        .first()
        .map(|(name, _)| name.clone())
        .unwrap_or_default();
    let style = match face.style {
        fontdb::Style::Italic => "Italic",
        fontdb::Style::Oblique => "Oblique",
        _ => "Regular",
    };
    let place = match &face.source {
        fontdb::Source::Binary(_) => "the binary".to_string(),
        fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
            path.display().to_string()
        }
    };
    format!("{name} {style}, from {place}")
}

impl Chain {
    fn load(fonts: &Fonts) -> Result<(Self, String), String> {
        let db = crate::font::database();
        // An empty family, or the bundled name, is the face in this binary: the same family
        // on the disk can be another cut, and italic text from a font nobody asked for is
        // worse than no fallback at all. The generic monospace family is not asked first
        // because it is answered from a set that has no order, and would draw a different
        // face on different runs of the same program.
        let bundled = crate::font::bundled_face(&db);
        let generic = db.query(&fontdb::Query {
            families: &[fontdb::Family::Monospace],
            weight: fontdb::Weight(fonts.weight.clamp(1, 1000)),
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        });
        let primary = if crate::font::is_bundled(&fonts.family) {
            bundled
        } else {
            crate::font::face_for(&db, &fonts.family, fonts.weight).map(|(id, _)| id)
        }
        .or(bundled)
        .or(generic)
        .or_else(|| db.faces().find(|face| face.monospaced).map(|face| face.id))
        .or_else(|| db.faces().next().map(|face| face.id))
        .ok_or_else(|| format!("no usable font among {} faces", db.len()))?;
        let name = db
            .face(primary)
            .and_then(|face| face.families.first().map(|(name, _)| name.clone()))
            .unwrap_or_default();
        let description = describe(&db, primary);
        // Bold text has its own face, at the weight the config names for it. A family with
        // no second cut answers with the same face, and that is no bold face at all: the
        // painter thickens the normal glyph instead.
        let bold_family = fonts.bold_family();
        let bold = if crate::font::is_bundled(bold_family) {
            None
        } else {
            crate::font::face_for(&db, bold_family, fonts.bold_weight)
                .map(|(id, _)| id)
                .filter(|id| *id != primary)
        };
        let bold_face = bold.map(|id| describe(&db, id));
        let mut rest: Vec<fontdb::ID> = db
            .faces()
            .filter(|face| face.id != primary && Some(face.id) != bold)
            .map(|face| face.id)
            .collect();
        // Monospaced faces first, because a fallback from one fits a cell better, then by
        // family name: the database hands its faces over in no order, and a glyph that the
        // primary face lacks must come from the same fallback on every run.
        rest.sort_by(|a, b| {
            let a = db.face(*a);
            let b = db.face(*b);
            let monospaced =
                |face: Option<&fontdb::FaceInfo>| !face.is_some_and(|face| face.monospaced);
            let name = |face: Option<&fontdb::FaceInfo>| {
                face.and_then(|face| face.families.first().map(|(name, _)| name.clone()))
                    .unwrap_or_default()
            };
            monospaced(a)
                .cmp(&monospaced(b))
                .then_with(|| name(a).cmp(&name(b)))
        });
        let mut candidates = Vec::with_capacity(rest.len() + 2);
        candidates.push(primary);
        let bold_index = bold.map(|id| {
            candidates.push(id);
            1
        });
        candidates.extend(rest);
        candidates.truncate(MAX_FACES);
        let primary_data = db.with_face_data(primary, |data, index| (data.to_vec(), index));
        Ok((
            Self {
                db,
                candidates,
                recent: Vec::new(),
                primary: primary_data,
                cache: Vec::new(),
                cached_bytes: 0,
                description,
                bold: bold_index,
                bold_face,
                weight: fonts.weight.clamp(1, 1000),
                bold_weight: fonts.bold_weight.clamp(1, 1000),
                clock: 0,
                reads: 0,
            },
            name,
        ))
    }

    /// The font database the chain and the shell share.
    fn database(&self) -> &fontdb::Database {
        &self.db
    }

    /// How many faces the chain may ask.
    fn face_count(&self) -> usize {
        self.candidates.len()
    }

    /// The system id of the face at `index`.
    fn id(&self, index: usize) -> fontdb::ID {
        self.candidates[index]
    }

    /// A face that answered recently and has `ch`. It is asked after the primary face,
    /// never before it, so a glyph the primary face has always comes from it.
    ///
    /// `Err` means the time slice ran out before every face in the list was asked, so the
    /// caller asks the list again from the start.
    fn recent_face(&mut self, ch: char, deadline: Instant) -> Result<Option<usize>, ()> {
        for index in self.recent.clone() {
            if Instant::now() >= deadline {
                return Err(());
            }
            if self.has(ch, index) {
                self.remember(index);
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    /// The first face in `start..end` that has a glyph for `ch`.
    ///
    /// `Err(next)` means the time slice ran out at face `next`: the caller resumes there,
    /// so a scan costs a fixed slice of time whatever the size of the fonts installed.
    fn scan(
        &mut self,
        ch: char,
        start: usize,
        end: usize,
        deadline: Instant,
    ) -> Result<Option<usize>, usize> {
        for index in start..end {
            if Instant::now() >= deadline {
                return Err(index);
            }
            if self.has(ch, index) {
                self.remember(index);
                return Ok(Some(index));
            }
        }
        Ok(None)
    }

    /// The first face with a glyph for `ch`, over the whole chain. The answer is exact,
    /// so a test can compare it with what the atlas drew.
    fn first_with(&mut self, ch: char) -> Option<usize> {
        let end = self.face_count();
        let mut start = 0;
        // A slow scan is resumed until it finishes, because "no face has it" has to be
        // the real answer. Each round gets a fresh slice and moves on at least one face,
        // so a slow system cannot leave this loop without an answer.
        while start < end {
            let deadline = Instant::now() + Duration::from_secs(10);
            match self.scan(ch, start, end, deadline) {
                Ok(Some(index)) => return Some(index),
                Ok(None) => return None,
                Err(next) => start = next.max(start + 1),
            }
        }
        None
    }

    /// Whether the face at `index` has a glyph for `ch`.
    fn has(&mut self, ch: char, index: usize) -> bool {
        let id = self.candidates[index];
        self.with_face(id, |data, face_index| {
            FontRef::from_index(data, face_index as usize)
                .map(|font| font.charmap().map(ch) != 0)
                .unwrap_or(false)
        })
        .unwrap_or(false)
    }

    /// Calls `use_it` with the data of face `id`: from the cache when the face is there,
    /// from the system otherwise.
    fn with_face<T>(&mut self, id: fontdb::ID, use_it: impl FnOnce(&[u8], u32) -> T) -> Option<T> {
        self.clock += 1;
        let clock = self.clock;
        // The primary face is in memory already: it is asked for every new character, so
        // reading it from the disk each time would make a failed lookup cost a file read.
        if self.candidates.first() == Some(&id) {
            if let Some((data, index)) = &self.primary {
                return Some(use_it(data, *index));
            }
        }
        if let Some(pos) = self
            .cache
            .iter()
            .position(|entry| entry.id == id && entry.filled == entry.len)
        {
            self.cache[pos].used = clock;
            let entry = &self.cache[pos];
            return Some(use_it(&entry.data, entry.index));
        }
        // A miss is not copied here: a scan asks thousands of faces, and copying each
        // one would cost more than reading the file again. Only a face that answers is
        // kept, by `keep_face`.
        self.reads += 1;
        self.db
            .with_face_data(id, |data, index| use_it(data, index))
    }

    /// Makes room for `len` more bytes. When a limit is reached the face used longest ago
    /// goes first.
    fn make_room(&mut self, len: usize) {
        while !self.cache.is_empty()
            && (self.cache.len() >= CACHE_FACES || self.cached_bytes + len > CACHE_BYTES)
        {
            let (pos, _) = self
                .cache
                .iter()
                .enumerate()
                .min_by_key(|(_, entry)| entry.used)
                .expect("the cache is not empty");
            self.cached_bytes -= self.cache[pos].len;
            self.cache.remove(pos);
        }
        self.cached_bytes += len;
    }

    /// The bytes the cache holds, so a test can see the limit works.
    fn cached_bytes(&self) -> usize {
        self.cached_bytes
    }

    /// How many faces the cache holds.
    fn cached_faces(&self) -> usize {
        self.cache.len()
    }

    /// How many times a face was read from the system.
    fn reads(&self) -> u64 {
        self.reads
    }

    /// Puts a face at the front of the recent list and keeps its data for the characters
    /// that come next.
    fn remember(&mut self, index: usize) {
        self.recent.retain(|other| *other != index);
        self.recent.insert(0, index);
        self.recent.truncate(RECENT_FACES);
        self.keep_face(index);
    }

    /// Starts keeping the face at `index`: the room is taken and the entry is made, and
    /// `fill` copies the bytes in over the frames that follow.
    ///
    /// A face inside a collection is read from the file of the collection, so the whole
    /// file is kept and the face index says which one inside it to use.
    fn keep_face(&mut self, index: usize) {
        let id = self.candidates[index];
        if self.cache.iter().any(|entry| entry.id == id) {
            return;
        }
        let Some(face) = self.db.face(id) else {
            return;
        };
        let source = face.source.clone();
        let face_index = face.index;
        let Some(len) = source_len(&source) else {
            return;
        };
        if len == 0 || len > CACHE_FACE_BYTES {
            return;
        }
        self.make_room(len);
        self.cache.push(Cached {
            id,
            data: Vec::with_capacity(len),
            len,
            filled: 0,
            index: face_index,
            used: self.clock,
            source,
        });
    }

    /// Copies one piece of the face being kept in, while the frame still has time. A piece
    /// is at most `FILL_CHUNK` bytes, so a big collection is spread over several frames and
    /// the characters of this frame still get their turn.
    fn fill(&mut self, deadline: Instant) {
        if Instant::now() >= deadline {
            return;
        }
        let Some(pos) = self.cache.iter().position(|entry| entry.filled < entry.len) else {
            return;
        };
        let (filled, len) = (self.cache[pos].filled, self.cache[pos].len);
        let end = (filled + FILL_CHUNK).min(len);
        let entry = &mut self.cache[pos];
        // Grown a piece at a time: the buffer of a 27 MB collection is not zeroed in one
        // frame, which cost about 3 ms when a face was first kept.
        entry.data.resize(end, 0);
        let copied = read_source(&entry.source, filled, &mut entry.data[filled..end]);
        match copied {
            Some(n) if n > 0 => self.cache[pos].filled += n,
            // The bytes cannot be read after all. The face is dropped, so it is read from
            // the system as before, instead of being tried again every frame.
            _ => {
                self.cached_bytes -= self.cache[pos].len;
                self.cache.remove(pos);
            }
        }
    }

    /// True while a face is still being copied in.
    fn filling(&self) -> bool {
        self.cache.iter().any(|entry| entry.filled < entry.len)
    }

    /// How many faces are fully copied in, so a test can see the fill finish.
    fn ready_faces(&self) -> usize {
        self.cache
            .iter()
            .filter(|entry| entry.filled == entry.len)
            .count()
    }

    /// Rasterises `ch` from the face at `weight`. A glyph wider than the cell is drawn
    /// smaller, so a wide fallback stays inside its box instead of being cropped.
    fn render(
        &mut self,
        id: fontdb::ID,
        ch: char,
        size: f32,
        italic: bool,
        box_w: u32,
        weight: u16,
    ) -> Option<Glyph> {
        let native = i32::from(self.db.face(id).map(|face| face.weight.0).unwrap_or(400));
        self.with_face(id, |data, index| {
            let font = FontRef::from_index(data, index as usize)?;
            let glyph = font.charmap().map(ch);
            if glyph == 0 {
                return None;
            }
            let mut render = Render::new(&[Source::Outline]);
            if italic {
                render.transform(Some(Transform::skew(
                    Angle::ZERO,
                    Angle::from_degrees(ITALIC_DEGREES),
                )));
            }
            let wght = swash::tag_from_bytes(b"wght");
            let variable = font.variations().find_by_tag(wght).is_some();
            if !variable {
                let delta = (i32::from(weight) - native).max(0) as f32;
                render.embolden(delta * EMBOLDEN_PER_WEIGHT * size);
            }
            let fit = box_w.saturating_sub(2 * PAD) as f32;
            let mut scale = size;
            let mut ctx = ScaleContext::new();
            for _ in 0..3 {
                let mut builder = ctx.builder(font).size(scale).hint(false);
                if variable {
                    builder = builder.variations(&[("wght", f32::from(weight))]);
                }
                let mut scaler = builder.build();
                let image = render.render(&mut scaler, glyph)?;
                let width = image.placement.width;
                if width as f32 <= fit || scale <= 1.0 {
                    return Some(Glyph {
                        left: image.placement.left,
                        top: image.placement.top,
                        width,
                        height: image.placement.height,
                        data: image.data.to_vec(),
                    });
                }
                scale *= fit / width as f32;
            }
            None
        })
        .flatten()
    }
}

/// How many bytes a face holds, or `None` when the file cannot be read.
fn source_len(source: &fontdb::Source) -> Option<usize> {
    match source {
        fontdb::Source::File(path) => std::fs::metadata(path).ok().map(|meta| meta.len() as usize),
        other => source_bytes(other).map(|bytes| bytes.len()),
    }
}

/// The bytes of a face that came from memory, or `None` when they are not reachable that
/// way. A face whose bytes we cannot reach without reading it is used but not kept: the
/// cache only holds what it can copy in without a full read first.
fn source_bytes(source: &fontdb::Source) -> Option<&[u8]> {
    match source {
        fontdb::Source::Binary(data) => Some(data.as_ref().as_ref()),
        _ => None,
    }
}

/// Copies bytes of a face into `buf`, starting at `offset`. `None` when the bytes cannot
/// be read, and `Some(0)` at the end of the file.
fn read_source(source: &fontdb::Source, offset: usize, buf: &mut [u8]) -> Option<usize> {
    match source {
        fontdb::Source::File(path) => read_file_at(path, offset, buf),
        other => {
            let bytes = source_bytes(other)?;
            if offset >= bytes.len() {
                return Some(0);
            }
            let end = (offset + buf.len()).min(bytes.len());
            let len = end - offset;
            buf[..len].copy_from_slice(&bytes[offset..end]);
            Some(len)
        }
    }
}

/// Reads part of a file into `buf`, without reading the whole file again.
fn read_file_at(path: &std::path::Path, offset: usize, buf: &mut [u8]) -> Option<usize> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(offset as u64)).ok()?;
    let mut done = 0;
    while done < buf.len() {
        match file.read(&mut buf[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some(done)
}

fn box_uv(slot: u32, width: u32, height: u32, box_w: u32, box_h: u32) -> [f32; 4] {
    let x = ((slot % COLUMNS) * box_w) as f32 / width as f32;
    let y = ((slot / COLUMNS) * box_h) as f32 / height as f32;
    [
        x,
        y,
        x + box_w as f32 / width as f32,
        y + box_h as f32 / height as f32,
    ]
}

#[allow(clippy::too_many_arguments)]
fn blit(
    atlas: &mut [u8],
    width: u32,
    height: u32,
    ox: u32,
    oy: u32,
    box_w: u32,
    box_h: u32,
    px: i32,
    py: i32,
    image_width: u32,
    image_height: u32,
    image: &[u8],
) {
    let image_w = image_width as i32;
    let image_h = image_height as i32;
    for yy in 0..image_h {
        let box_y = py + yy;
        if box_y < 0 || box_y >= box_h as i32 {
            continue;
        }
        for xx in 0..image_w {
            let box_x = px + xx;
            if box_x < 0 || box_x >= box_w as i32 {
                continue;
            }
            let alpha = image[(yy * image_w + xx) as usize];
            if alpha == 0 {
                continue;
            }
            let x = ox as i32 + box_x;
            let y = oy as i32 + box_y;
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                continue;
            }
            let idx = ((y as u32 * width + x as u32) * 4) as usize;
            atlas[idx] = 255;
            atlas[idx + 1] = 255;
            atlas[idx + 2] = 255;
            atlas[idx + 3] = alpha;
        }
    }
}
