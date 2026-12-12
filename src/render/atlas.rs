//! Glyph atlas: ASCII from the system monospace font, rasterised once with `swash`
//! and uploaded as one RGBA texture.
//!
//! One box per character holds the glyph plus padding, so the renderer can draw
//! a box per cell without asking the rasteriser for placements at frame time.
//! The atlas holds two shapes of every character, upright and slanted, because
//! italic text needs its own rasterisation. Bold is not a separate shape: the
//! painter draws the upright glyph twice, one pixel apart, which thickens it.
//! The last box is solid white and is used for cell backgrounds, underlines and
//! the cursor.

use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Transform};
use swash::FontRef;

const FIRST_CHAR: u32 = 32;
const LAST_CHAR: u32 = 126;
const COLUMNS: u32 = 16;
const GLYPHS: u32 = LAST_CHAR - FIRST_CHAR + 1;
const STYLES: u32 = 2;
const PAD: u32 = 4;
/// How far the top of a slanted glyph leans from the bottom, in degrees.
const ITALIC_DEGREES: f32 = 14.0;

pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub cell_w: u32,
    pub cell_h: u32,
    pub box_w: u32,
    pub box_h: u32,
    pub pad: u32,
    /// Normalised texture rectangle for each character and style, indexed by
    /// `style * GLYPHS + (ch - 32)`, where style 0 is upright and style 1 is slanted.
    pub uv: Vec<[f32; 4]>,
    /// Normalised centre of the solid white box.
    pub solid_uv: [f32; 2],
    pub font_name: String,
}

impl Atlas {
    /// The texture rectangle for `ch`, or `None` when the atlas has no glyph for it.
    pub fn uv(&self, ch: char, italic: bool) -> Option<[f32; 4]> {
        let code = ch as u32;
        if !(FIRST_CHAR..=LAST_CHAR).contains(&code) {
            return None;
        }
        let style = usize::from(italic);
        self.uv
            .get(style * GLYPHS as usize + (code - FIRST_CHAR) as usize)
            .copied()
    }

    /// `family` is the configured name; an empty one, or one the system does not
    /// have, falls back to the generic monospace face.
    pub fn build(font_size: f32, family: &str) -> Result<Self, String> {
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
        let id = db
            .query(&query)
            .or_else(|| db.faces().find(|face| face.monospaced).map(|face| face.id))
            .or_else(|| db.faces().next().map(|face| face.id))
            .ok_or_else(|| format!("no usable font among {} faces", db.len()))?;
        let family = db
            .face(id)
            .map(|face| {
                face.families
                    .first()
                    .map(|(name, _)| name.clone())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let (data, index) = db
            .with_face_data(id, |data, index| (data.to_vec(), index))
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
        let block_rows = GLYPHS.div_ceil(COLUMNS);
        let rows = block_rows * STYLES + 1; // one extra row for the solid box
        let width = COLUMNS * box_w;
        let height = rows * box_h;
        let mut data = vec![0u8; (width * height * 4) as usize];

        let sources = [Source::Outline];
        let mut ctx = ScaleContext::new();
        let mut scaler = ctx.builder(font).size(font_size).hint(true).build();

        for style in 0..STYLES {
            let italic = style == 1;
            let mut render = Render::new(&sources);
            if italic {
                render.transform(Some(Transform::skew(
                    Angle::ZERO,
                    Angle::from_degrees(ITALIC_DEGREES),
                )));
            }
            for ch in FIRST_CHAR..=LAST_CHAR {
                let glyph_id = charmap.map(ch);
                if glyph_id == 0 {
                    continue;
                }
                let Some(image) = render.render(&mut scaler, glyph_id) else {
                    continue;
                };
                let slot = style * GLYPHS + (ch - FIRST_CHAR);
                let ox = (slot % COLUMNS) * box_w;
                let oy = (slot / COLUMNS) * box_h;
                let px = PAD as i32 + image.placement.left;
                let py = PAD as i32 + ascent.round() as i32 - image.placement.top;
                blit(
                    &mut data,
                    width,
                    height,
                    ox,
                    oy,
                    box_w,
                    box_h,
                    px,
                    py,
                    image.placement.width,
                    image.placement.height,
                    &image.data,
                );
            }
        }

        // The solid box: opaque white, for backgrounds, underlines and the cursor.
        let slot = block_rows * STYLES * COLUMNS;
        let ox = (slot % COLUMNS) * box_w;
        let oy = (slot / COLUMNS) * box_h;
        for y in 0..box_h {
            for x in 0..box_w {
                let idx = (((oy + y) * width + ox + x) * 4) as usize;
                data[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }

        let mut uv = Vec::with_capacity((STYLES * GLYPHS) as usize);
        for slot in 0..(STYLES * GLYPHS) {
            uv.push(box_uv(slot, width, height, box_w, box_h));
        }

        let solid_uv = [
            (ox as f32 + box_w as f32 / 2.0) / width as f32,
            (oy as f32 + box_h as f32 / 2.0) / height as f32,
        ];

        Ok(Self {
            width,
            height,
            data,
            cell_w,
            cell_h,
            box_w,
            box_h,
            pad: PAD,
            uv,
            solid_uv,
            font_name: family,
        })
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
