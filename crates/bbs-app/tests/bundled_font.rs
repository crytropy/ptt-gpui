use std::collections::BTreeSet;

use bbs_app::{bundled_font, fake_page::fake_page};
use bbs_screen::{COLUMNS, Glyph, Position, ROWS};
use ttf_parser::{Face, name_id};

fn face() -> Face<'static> {
    Face::parse(bundled_font::DATA, 0).unwrap()
}

fn advance(face: &Face, character: char) -> Option<u16> {
    face.glyph_hor_advance(face.glyph_index(character)?)
}

fn characters_on_the_fake_page() -> (BTreeSet<char>, BTreeSet<char>) {
    let page = fake_page();
    let mut narrow = BTreeSet::new();
    let mut wide = BTreeSet::new();
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            match page.cell(Position { row, column }).glyph {
                Glyph::Narrow(character) => narrow.insert(character),
                Glyph::WideLeft(character) | Glyph::WideRight(character) => wide.insert(character),
            };
        }
    }
    (narrow, wide)
}

#[test]
fn the_family_name_is_the_one_the_app_asks_for() {
    let has_family = face()
        .names()
        .into_iter()
        .filter(|name| name.name_id == name_id::FAMILY)
        .any(|name| name.to_string().as_deref() == Some(bundled_font::FAMILY));
    assert!(has_family);
}

#[test]
fn every_ascii_character_is_half_an_em_wide_and_a_chinese_character_is_one_em() {
    let face = face();
    assert_eq!(face.units_per_em(), 1000);
    for character in ' '..='~' {
        assert_eq!(advance(&face, character), Some(500), "{character:?}");
    }
    for character in "中文龜鬱★○●…，".chars() {
        assert_eq!(advance(&face, character), Some(1000), "{character:?}");
    }
}

#[test]
fn every_fake_page_character_is_in_the_font_and_fits_its_cells() {
    let face = face();
    let (narrow, wide) = characters_on_the_fake_page();
    for (characters, cell_width) in [(narrow, 500), (wide, 1000)] {
        for character in characters {
            let width = advance(&face, character).unwrap_or_else(|| panic!("no {character:?}"));
            assert!(width <= cell_width, "{character:?} is {width} wide");
        }
    }
}
