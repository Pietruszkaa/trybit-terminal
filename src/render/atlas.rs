//! Glyph atlas for the phase 3 spike: ASCII from the system monospace font,
//! rasterised once with `swash` and uploaded as one RGBA texture.
//!
//! One box per character holds the glyph plus padding, so the renderer can draw
//! a box per cell without asking the rasteriser for placements at frame time.
//! The last box is solid white and is used for cell backgrounds.

use swash::scale::{Render, ScaleContext, Source};
use swash::FontRef;

const FIRST_CHAR: u32 = 32;
const LAST_CHAR: u32 = 126;
const COLUMNS: u32 = 16;
const PAD: u32 = 4;

pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub cell_w: u32,
    pub cell_h: u32,
    pub box_w: u32,
    pub box_h: u32,
    pub pad: u32,
    /// Normalised texture rectangle for each character, indexed by `ch - 32`.
    pub uv: Vec<[f32; 4]>,
    /// Normalised centre of the solid white box.
    pub solid_uv: [f32; 2],
    pub font_name: String,
}

impl Atlas {
    pub fn build(font_size: f32) -> Result<Self, String> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let query = fontdb::Query {
            families: &[fontdb::Family::Monospace],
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
        let slots = LAST_CHAR - FIRST_CHAR + 2; // characters plus one solid box
        let rows = slots.div_ceil(COLUMNS);
        let width = COLUMNS * box_w;
        let height = rows * box_h;
        let mut data = vec![0u8; (width * height * 4) as usize];

        let mut ctx = ScaleContext::new();
        let mut scaler = ctx.builder(font).size(font_size).hint(true).build();
        let render = Render::new(&[Source::Outline]);

        for ch in FIRST_CHAR..=LAST_CHAR {
            let glyph_id = charmap.map(ch);
            if glyph_id == 0 {
                continue;
            }
            let Some(image) = render.render(&mut scaler, glyph_id) else {
                continue;
            };
            let slot = ch - FIRST_CHAR;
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

        // The solid box: opaque white, for backgrounds and the cursor.
        let slot = LAST_CHAR - FIRST_CHAR + 1;
        let ox = (slot % COLUMNS) * box_w;
        let oy = (slot / COLUMNS) * box_h;
        for y in 0..box_h {
            for x in 0..box_w {
                let idx = (((oy + y) * width + ox + x) * 4) as usize;
                data[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }

        let mut uv = Vec::with_capacity((LAST_CHAR - FIRST_CHAR + 1) as usize);
        for slot in 0..=(LAST_CHAR - FIRST_CHAR) {
            let x = ((slot % COLUMNS) * box_w) as f32 / width as f32;
            let y = ((slot / COLUMNS) * box_h) as f32 / height as f32;
            uv.push([
                x,
                y,
                x + box_w as f32 / width as f32,
                y + box_h as f32 / height as f32,
            ]);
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
