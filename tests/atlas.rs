//! The glyph atlas rasterises on demand and asks the fallback chain for characters the
//! first face does not have. No GPU is needed: the atlas is pixels in memory.

use trybit_terminal::render::atlas::Atlas;

fn atlas() -> Atlas {
    Atlas::build(15.0, "").expect("a system monospace face")
}

#[test]
fn a_character_is_rasterised_the_first_time_the_screen_shows_it() {
    let mut atlas = atlas();
    assert!(atlas.uv('A', false).is_none(), "nothing is rasterised yet");

    let changed = atlas.ensure([('A', false)]);
    assert!(changed, "a new character changes the pixels");
    assert!(atlas.uv('A', false).is_some(), "the atlas now has it");
    assert_eq!(atlas.uv('A', true), atlas.uv('A', true));

    assert!(!atlas.ensure([('A', false)]), "a second look costs nothing");
}

#[test]
fn the_chain_answers_whether_a_face_has_the_character() {
    let mut atlas = atlas();
    // These are the kinds of characters a monospace face often lacks.
    for ch in ['中', 'Θ', 'א', '☃', 'あ', '→', '─', 'é'] {
        let face = atlas.resolved_face(ch);
        let before = atlas.glyphs();
        atlas.ensure([(ch, false)]);
        let u = atlas.uv(ch, false);
        let drawn = atlas.drawn_by(ch, false);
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

#[test]
fn a_character_no_face_has_draws_nothing_and_is_not_asked_again() {
    let mut atlas = atlas();
    // U+0378 is unassigned, so no font can have it.
    let unassigned = '\u{0378}';
    assert_eq!(atlas.resolved_face(unassigned), None);
    assert!(!atlas.ensure([(unassigned, false)]));
    assert!(atlas.uv(unassigned, false).is_none());
    let glyphs = atlas.glyphs();
    assert!(!atlas.ensure([(unassigned, false)]), "the answer is cached");
    assert_eq!(atlas.glyphs(), glyphs);
}

#[test]
fn the_atlas_grows_by_rows_and_keeps_what_it_had() {
    let mut atlas = atlas();
    let (width, height) = (atlas.width, atlas.height);

    let wanted: Vec<char> = (32u8..=126).map(char::from).chain(['é', '─']).collect();
    atlas.ensure(wanted.iter().map(|ch| (*ch, false)));

    assert_eq!(atlas.width, width, "the width is 16 boxes wide");
    assert!(atlas.height > height, "the atlas added rows");
    assert!(atlas.glyphs() > 90, "every printable ASCII character is in");
    for ch in ['a', 'Z', '~', '─'] {
        assert!(atlas.uv(ch, false).is_some(), "{ch} survived the growth");
    }
    let uv = atlas.uv('a', false).expect("a");
    assert!(uv[2] > uv[0] && uv[3] > uv[1], "the rectangle is not empty");
}
