//! The glyph atlas rasterises on demand and asks the fallback chain for characters the
//! first face does not have. No GPU is needed: the atlas is pixels in memory.

use trybit_terminal::font::Fonts;
use trybit_terminal::render::atlas::{Atlas, GlyphKey, CACHE_BYTES, CACHE_FACES, CACHE_FACE_BYTES};

fn atlas() -> Atlas {
    Atlas::build(15.0, "").expect("the bundled monospace face")
}

#[test]
fn a_character_is_rasterised_the_first_time_the_screen_shows_it() {
    let mut atlas = atlas();
    assert!(
        atlas.uv(('A', false)).is_none(),
        "nothing is rasterised yet"
    );

    let changed = atlas.ensure([('A', false)]);
    assert!(changed, "a new character changes the pixels");
    assert!(atlas.uv(('A', false)).is_some(), "the atlas now has it");
    assert_eq!(atlas.uv(('A', true)), atlas.uv(('A', true)));

    assert!(!atlas.ensure([('A', false)]), "a second look costs nothing");
}

#[test]
fn the_chain_answers_whether_a_face_has_the_character() {
    let mut atlas = atlas();
    // These are the kinds of characters a monospace face often lacks.
    for ch in ['中', 'Θ', 'א', '☃', 'あ', '→', '─', 'é'] {
        let face = atlas.resolved_face(ch);
        let before = atlas.glyphs();
        // A scan cut short by the frame's budget is resumed, so a character can take more
        // than one call. It is finished here before the result is looked at.
        let mut frames = 0;
        atlas.ensure([(ch, false)]);
        while atlas.pending() {
            atlas.ensure([(ch, false)]);
            frames += 1;
            assert!(frames < 2000, "{ch}: the scan stops making progress");
        }
        let u = atlas.uv((ch, false));
        let drawn = atlas.drawn_by((ch, false));
        assert_eq!(
            u.is_some(),
            drawn.is_some(),
            "{ch}: a box and a face go together"
        );
        if let Some(index) = drawn {
            assert!(
                face.is_some_and(|first| first <= index),
                "{ch}: drawn by face {index}, but the chain's first answer was {face:?}"
            );
        } else {
            assert_eq!(
                atlas.glyphs(),
                before,
                "{ch}: nothing was drawn, so no box is used"
            );
        }
        if let Some(index) = drawn {
            eprintln!("{ch}: drawn by face {index} of {}", atlas.face_count());
        }
    }
}

/// The bundled face has one cut, so bold text has no face of its own: the glyph is
/// thickened to the bold weight from the same face.
#[test]
fn bold_text_is_thickened_when_the_family_has_no_bold_cut() {
    let mut atlas = atlas();
    let bold = GlyphKey {
        ch: 'B',
        italic: false,
        bold: true,
    };
    let normal = GlyphKey::plain('B');
    atlas.ensure([normal, bold]);
    while atlas.pending() {
        atlas.ensure([normal, bold]);
    }
    assert!(atlas.uv(normal).is_some() && atlas.uv(bold).is_some());
    assert_ne!(atlas.uv(normal), atlas.uv(bold), "each style has its box");
    assert_eq!(
        atlas.drawn_by(bold),
        atlas.drawn_by(normal),
        "the same face drew both"
    );
}

/// A weight change on a single-cut family rasterises the glyph differently, for
/// normal text and for bold text.
#[test]
fn the_font_weights_thicken_a_face_with_one_cut() {
    let build = |weight, bold_weight, key| {
        let fonts = Fonts {
            family: String::new(),
            weight,
            bold_family: String::new(),
            bold_weight,
        };
        let mut atlas = Atlas::build(15.0, fonts).expect("an atlas");
        atlas.ensure([key]);
        while atlas.pending() {
            atlas.ensure([key]);
        }
        atlas.data
    };
    let normal = GlyphKey::plain('B');
    let bold = GlyphKey {
        ch: 'B',
        italic: false,
        bold: true,
    };
    assert_ne!(
        build(400, 700, normal),
        build(800, 700, normal),
        "a heavier normal weight changes the glyph pixels"
    );
    assert_ne!(
        build(400, 700, bold),
        build(400, 900, bold),
        "a heavier bold weight changes the glyph pixels"
    );
}

/// A family with a real bold cut draws bold glyphs from that cut.
/// The machine must have the family; a system without it has nothing to prove here.
#[test]
fn bold_text_is_drawn_from_the_bold_face_when_the_family_has_one() {
    let fonts = Fonts {
        family: "Liberation Mono".to_string(),
        weight: 400,
        bold_family: String::new(),
        bold_weight: 700,
    };
    let mut atlas = Atlas::build(15.0, fonts).expect("an atlas");
    if atlas.font_name != "Liberation Mono" {
        return;
    }
    let bold = GlyphKey {
        ch: 'B',
        italic: false,
        bold: true,
    };
    let normal = GlyphKey::plain('B');
    atlas.ensure([normal, bold]);
    while atlas.pending() {
        atlas.ensure([normal, bold]);
    }
    assert!(atlas.uv(bold).is_some(), "bold text is drawn");
    assert_ne!(
        atlas.drawn_by(bold),
        atlas.drawn_by(normal),
        "bold came from a face of its own"
    );
}

#[test]
fn a_character_no_face_has_draws_nothing_and_is_not_asked_again() {
    let mut atlas = atlas();
    // Some icon faces claim unassigned code points, so take one that no installed face has.
    let unassigned = ['\u{0378}', '\u{10FFFF}', '\u{FDD0}']
        .into_iter()
        .find(|ch| atlas.resolved_face(*ch).is_none())
        .expect("a character no installed face has");
    assert!(!atlas.ensure([(unassigned, false)]));
    assert!(atlas.uv((unassigned, false)).is_none());
    let glyphs = atlas.glyphs();
    assert!(!atlas.ensure([(unassigned, false)]), "the answer is cached");
    assert_eq!(atlas.glyphs(), glyphs);
}

#[test]
fn the_atlas_grows_by_rows_and_keeps_what_it_had() {
    let mut atlas = atlas();
    let (width, height) = (atlas.width, atlas.height);

    let wanted: Vec<char> = (32u8..=126).map(char::from).chain(['é', '─']).collect();
    let screen = || wanted.iter().map(|ch| (*ch, false));
    atlas.ensure(screen());
    while atlas.pending() {
        atlas.ensure(screen());
    }

    assert_eq!(atlas.width, width, "the width is 16 boxes wide");
    assert!(atlas.height > height, "the atlas added rows");
    assert!(atlas.glyphs() > 90, "every printable ASCII character is in");
    for ch in ['a', 'Z', '~', '─'] {
        assert!(atlas.uv((ch, false)).is_some(), "{ch} survived the growth");
    }
    let uv = atlas.uv(('a', false)).expect("a");
    assert!(uv[2] > uv[0] && uv[3] > uv[1], "the rectangle is not empty");
}

/// A screen of new text is metered: the frame draws a few characters and asks for
/// another frame, instead of stalling while two thousand glyphs are rasterised.
#[test]
#[ignore = "needs system fallback faces; startup database is bundled-only"]
fn a_screen_of_new_characters_is_drawn_over_several_frames() {
    let mut atlas = atlas();
    let chars: Vec<char> = (0x4E00u32..0x4E00 + 240)
        .filter_map(char::from_u32)
        .collect();
    let screen = || chars.iter().map(|ch| (*ch, false));

    let before = atlas.glyphs();
    atlas.ensure(screen());
    let first = atlas.glyphs() - before;
    assert!(
        atlas.pending(),
        "a screen of new characters is not finished in one frame"
    );
    assert!(
        first <= 16,
        "one frame adds at most 16 glyphs, this one added {first}"
    );

    let mut frames = 1;
    while atlas.pending() {
        atlas.ensure(screen());
        frames += 1;
        assert!(frames < 2000, "the atlas stops making progress");
    }
    assert!(frames > 1, "it took more than one frame, as it must");
    assert!(
        atlas.glyphs() - before > 200,
        "the screen is drawn in the end: {} glyphs",
        atlas.glyphs() - before
    );
    assert!(
        atlas.uv((chars[0], false)).is_some(),
        "the first character is in"
    );
    assert!(
        atlas.glyphs() - before <= chars.len() as u32,
        "a character takes one box, not one per frame it waited: {} boxes for {} characters",
        atlas.glyphs() - before,
        chars.len()
    );
}

/// The data of a face is read once and kept, so a screen of new Chinese text does not read
/// the 18 MB collection again for every character.
#[test]
#[ignore = "needs system fallback faces; startup database is bundled-only"]
fn a_face_is_read_once_however_many_characters_arrive() {
    let mut atlas = atlas();
    let chars: Vec<char> = (0x4E00u32..0x4E00 + 600)
        .filter_map(char::from_u32)
        .collect();
    let screen = || chars.iter().map(|ch| (*ch, false));

    // The first characters pay for the scan that finds the face.
    let mut drawn = 0;
    while drawn < 40 {
        let before = atlas.glyphs();
        atlas.ensure(screen());
        drawn += atlas.glyphs() - before;
    }
    let reads = atlas.face_reads();
    assert!(reads > 0, "the scan reads the faces it asks");
    assert!(atlas.cached_faces() >= 1, "the face that answered is kept");
    assert!(
        atlas.cached_bytes() <= CACHE_BYTES,
        "the cache stays inside its memory limit: {} bytes",
        atlas.cached_bytes()
    );
    assert!(
        atlas.cached_bytes() <= CACHE_FACES * CACHE_FACE_BYTES,
        "the cache keeps at most {} faces of at most {} bytes",
        CACHE_FACES,
        CACHE_FACE_BYTES
    );

    let mut frames = 0;
    while atlas.pending() {
        atlas.ensure(screen());
        frames += 1;
        assert!(frames < 2000, "the atlas stops making progress");
    }
    assert!(
        atlas.glyphs() > 500,
        "the screen is drawn: {} glyphs",
        atlas.glyphs()
    );
    assert_eq!(
        atlas.face_reads(),
        reads,
        "the kept face is used again instead of being read for each character"
    );
}

/// A face is copied into the cache over several frames, so a big collection never lands
/// in one frame, and the atlas stays pending until the copy is done.
#[test]
#[ignore = "needs system fallback faces; startup database is bundled-only"]
fn a_face_is_copied_into_the_cache_over_several_frames() {
    let mut atlas = atlas();
    let screen = || {
        [(0x4E00u32, false)]
            .into_iter()
            .filter_map(|(code, italic)| char::from_u32(code).map(|ch| (ch, italic)))
    };

    atlas.ensure(screen());
    if atlas.filling_cache() {
        assert!(
            atlas.cached_faces() > 0,
            "the face that answered is being kept"
        );
        assert_eq!(
            atlas.cached_ready(),
            0,
            "a face is not used until its copy is done"
        );
        assert!(
            atlas.pending(),
            "the atlas asks for another frame while a face is being copied"
        );
    }

    let mut frames = 0;
    while atlas.pending() {
        atlas.ensure(screen());
        frames += 1;
        assert!(frames < 1000, "the copy stops making progress");
    }
    assert_eq!(
        atlas.cached_ready(),
        atlas.cached_faces(),
        "every kept face is copied in full"
    );
    assert!(!atlas.filling_cache(), "no copy is left open");
}

/// A character keeps the face that answered for it, and the primary face is asked
/// before any fallback: an icon drawn from a fallback face must not draw the letters
/// typed after it. This is the bug that made one letter of a line a different font.
#[test]
#[ignore = "needs system fallback faces; startup database is bundled-only"]
fn a_character_keeps_one_face_and_the_primary_one_is_asked_first() {
    let mut atlas = atlas();
    let icon = '中';
    atlas.ensure([(icon, false)]);
    while atlas.pending() {
        atlas.ensure([(icon, false)]);
    }
    let icon_face = atlas.drawn_by((icon, false)).expect("a face has the icon");
    assert_ne!(icon_face, 0, "the primary face does not have the icon");

    // The letters typed after the icon come from the primary face, not the icon's face.
    let typed = ['z', 'e', 'l', 'l', 'i', 'j'];
    let screen = || typed.iter().map(|ch| (*ch, false));
    atlas.ensure(screen());
    while atlas.pending() {
        atlas.ensure(screen());
    }
    for ch in typed {
        assert_eq!(
            atlas.drawn_by((ch, false)),
            Some(0),
            "'{ch}' is drawn by the primary face"
        );
    }
}
