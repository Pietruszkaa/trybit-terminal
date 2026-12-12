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
//! Italic text uses its own rasterisation, slanted by `ITALIC_DEGREES`. Bold is not a
//! separate shape: the painter draws the upright glyph twice, one pixel apart.

use std::collections::{HashMap, HashSet};

use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Transform};
use swash::FontRef;

const COLUMNS: u32 = 16;
const PAD: u32 = 4;
/// How far the top of a slanted glyph leans from the bottom, in degrees.
const ITALIC_DEGREES: f32 = 14.0;
/// Rows added when the atlas is full.
const GROW_ROWS: u32 = 8;
/// How many faces the chain tries for one character.
const MAX_FACES: usize = 4096;
/// How many faces that answered are tried first next time. A system with 2,000 faces
/// costs a file read per face to answer for one character, so the faces that worked are
/// asked before the rest; without this, each new CJK character pays the whole scan.
const RECENT_FACES: usize = 8;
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
    /// Moves whenever the pixels change. The painter uploads the texture again when it
    /// differs from the generation it last uploaded.
    pub generation: u64,
    /// The box each character sits in. The texture rectangle is worked out when it is
    /// asked for, because the atlas grows and every rectangle would go stale.
    slots: HashMap<(char, bool), u32>,
    /// Which face drew each character, so a test can see the chain at work.
    drawn_by: HashMap<(char, bool), usize>,
    /// Characters no face can draw, so the chain is not asked twice.
    missing: HashSet<(char, bool)>,
    faces: Chain,
    font_size: f32,
    ascent: f32,
    rows: u32,
    glyphs: u32,
}

impl Atlas {
    /// The texture rectangle for `ch`, or `None` when no face has a glyph for it.
    pub fn uv(&self, ch: char, italic: bool) -> Option<[f32; 4]> {
        self.slots
            .get(&(ch, italic))
            .map(|slot| box_uv(*slot, self.width, self.height, self.box_w, self.box_h))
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
        self.faces.candidates.len().min(MAX_FACES)
    }

    /// Which face in the chain has `ch`: 0 is the primary, above 0 is a fallback.
    pub fn resolved_face(&mut self, ch: char) -> Option<usize> {
        self.faces.first_with(ch, 0)
    }

    /// Which face drew `ch`, once the atlas has it.
    pub fn drawn_by(&self, ch: char, italic: bool) -> Option<usize> {
        self.drawn_by.get(&(ch, italic)).copied()
    }

    /// Rasterises every character it is given that it does not have yet. Returns true
    /// when the pixels changed, so the caller can upload the texture again.
    pub fn ensure<I>(&mut self, cells: I) -> bool
    where
        I: IntoIterator<Item = (char, bool)>,
    {
        let mut changed = false;
        for (ch, italic) in cells {
            if self.slots.contains_key(&(ch, italic)) || self.missing.contains(&(ch, italic)) {
                continue;
            }
            if self.glyphs >= MAX_GLYPHS {
                break;
            }
            if self.add(ch, italic) {
                changed = true;
            } else {
                self.missing.insert((ch, italic));
            }
        }
        changed
    }

    /// `family` is the configured name; an empty one, or one the system does not have,
    /// falls back to the generic monospace face. Nothing is rasterised here: the first
    /// `ensure` call does that, once the screen says which characters matter.
    pub fn build(font_size: f32, family: &str) -> Result<Self, String> {
        let (faces, name) = Chain::load(family)?;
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
        let cell_h = (font_size * 1.3).ceil().max(1.0) as u32;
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
            generation: 1,
            slots: HashMap::new(),
            drawn_by: HashMap::new(),
            missing: HashSet::new(),
            faces,
            font_size,
            ascent,
            rows: 1,
            glyphs: 1,
        })
    }

    /// Rasterises one character into the next free box.
    ///
    /// The chain is walked, not just asked once: a face can map a character to a glyph
    /// with no outline (a colour emoji, for one), and the next face that has it may draw.
    fn add(&mut self, ch: char, italic: bool) -> bool {
        let mut start = 0;
        let mut chosen = None;
        while let Some(index) = self.faces.first_with(ch, start) {
            let id = self.faces.candidates[index];
            if let Some(glyph) = self
                .faces
                .render(id, ch, self.font_size, italic, self.box_w)
            {
                chosen = Some((index, glyph));
                break;
            }
            start = index + 1;
        }
        let Some((index, glyph)) = chosen else {
            return false;
        };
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
        self.slots.insert((ch, italic), slot);
        self.drawn_by.insert((ch, italic), index);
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

/// A glyph as pixels, ready to blit. The rasteriser's image borrows its scaler, so the
/// pixels are copied out before the face data is released.
struct Glyph {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    data: Vec<u8>,
}

/// The system faces, and which one has a glyph for a character.
struct Chain {
    db: fontdb::Database,
    /// The primary face first, then the monospaced faces, then the rest.
    candidates: Vec<fontdb::ID>,
    /// The faces that most recently had an answer, tried before the rest.
    recent: Vec<usize>,
}

impl Chain {
    fn load(family: &str) -> Result<(Self, String), String> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let families: &[fontdb::Family] = if family.trim().is_empty() {
            &[fontdb::Family::Monospace]
        } else {
            &[fontdb::Family::Name(family), fontdb::Family::Monospace]
        };
        let query = fontdb::Query {
            families,
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        let primary = db
            .query(&query)
            .or_else(|| db.faces().find(|face| face.monospaced).map(|face| face.id))
            .or_else(|| db.faces().next().map(|face| face.id))
            .ok_or_else(|| format!("no usable font among {} faces", db.len()))?;
        let name = db
            .face(primary)
            .and_then(|face| face.families.first().map(|(name, _)| name.clone()))
            .unwrap_or_default();
        let mut rest: Vec<fontdb::ID> = db
            .faces()
            .filter(|face| face.id != primary)
            .map(|face| face.id)
            .collect();
        // Monospaced faces first: a fallback from one fits a cell better. The sort is
        // stable, so faces keep the order the database found them in.
        rest.sort_by_key(|id| !db.face(*id).map(|face| face.monospaced).unwrap_or(false));
        let mut candidates = Vec::with_capacity(rest.len() + 1);
        candidates.push(primary);
        candidates.extend(rest);
        Ok((
            Self {
                db,
                candidates,
                recent: Vec::new(),
            },
            name,
        ))
    }

    /// The index of the first face at or after `start` that has a glyph for `ch`.
    ///
    /// The faces that answered recently are asked first: a system with thousands of
    /// faces makes a full scan cost a file read per face, and every CJK character would
    /// pay it. The scan is exact: a face the cache skips is still reached below.
    fn first_with(&mut self, ch: char, start: usize) -> Option<usize> {
        if start == 0 {
            for index in self.recent.clone() {
                if self.has(ch, index) {
                    self.remember(index);
                    return Some(index);
                }
            }
        }
        for index in start..self.candidates.len().min(MAX_FACES) {
            if self.has(ch, index) {
                self.remember(index);
                return Some(index);
            }
        }
        None
    }

    /// Whether the face at `index` has a glyph for `ch`.
    fn has(&self, ch: char, index: usize) -> bool {
        let id = self.candidates[index];
        self.db
            .with_face_data(id, |data, face_index| {
                FontRef::from_index(data, face_index as usize)
                    .map(|font| font.charmap().map(ch) != 0)
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    }

    /// Puts a face at the front of the recent list.
    fn remember(&mut self, index: usize) {
        self.recent.retain(|other| *other != index);
        self.recent.insert(0, index);
        self.recent.truncate(RECENT_FACES);
    }

    /// Rasterises `ch` from the face. A glyph wider than the cell is drawn smaller, so
    /// a wide fallback stays inside its box instead of being cropped.
    fn render(
        &self,
        id: fontdb::ID,
        ch: char,
        size: f32,
        italic: bool,
        box_w: u32,
    ) -> Option<Glyph> {
        self.db
            .with_face_data(id, |data, index| {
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
                let fit = box_w.saturating_sub(2 * PAD) as f32;
                let mut scale = size;
                let mut ctx = ScaleContext::new();
                for _ in 0..3 {
                    let mut scaler = ctx.builder(font).size(scale).hint(true).build();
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
