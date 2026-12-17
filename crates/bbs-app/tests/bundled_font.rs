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
fn every_name_of_the_bundled_family_is_known() {
    let names: BTreeSet<_> = face()
        .names()
        .into_iter()
        .filter(|name| name.name_id == name_id::FAMILY)
        .filter_map(|name| name.to_string())
        .collect();
    let known = bundled_font::ALL_FAMILY_NAMES.map(str::to_owned);
    assert_eq!(names, BTreeSet::from(known));
}

#[test]
fn the_line_height_constants_are_the_ones_in_the_font() {
    let face = face();
    assert_eq!((face.ascender(), face.descender()), (965, -285));
    assert_eq!(bundled_font::ASCENT_PER_EM, 0.965);
    assert_eq!(bundled_font::DESCENT_PER_EM, 0.285);
}

const CUT_BY_LESS_THAN_A_FORTIETH_OF_THE_FONT_SIZE: &str =
    "ÀÁÂÃÅÈÉÊÌÍÎÑÒÓÔÕÙÚÛÝǘǚǜỲ\u{212b}\u{e0b9}\u{e0bb}\u{e0bd}\u{e0bf}";

#[test]
fn every_character_a_site_can_send_fits_its_cells_except_a_few_accented_capitals() {
    let face = face();
    let drawn_by_the_font = (' '..='\u{ffff}')
        .filter(|character| bbs_codec::encode(&character.to_string()).is_ok())
        .filter(|character| !('\u{2500}'..='\u{259f}').contains(character))
        .filter(|character| !"◢◣◤◥".contains(*character));
    let mut checked = 0;
    let mut cut = String::new();
    for character in drawn_by_the_font {
        let Some(glyph) = face.glyph_index(character) else {
            continue;
        };
        let Some(ink) = face.glyph_bounding_box(glyph) else {
            continue;
        };
        checked += 1;
        let cells = if character.is_ascii() { 500 } else { 1000 };
        let centering = (cells - face.glyph_hor_advance(glyph).unwrap() as i16) / 2;
        let outside = [
            -(ink.x_min + centering),
            ink.x_max + centering - cells,
            ink.y_max - 965,
            -285 - ink.y_min,
        ]
        .into_iter()
        .max()
        .unwrap();
        if outside > 0 {
            cut.push(character);
        }
        assert!(outside < 25, "{character:?} is cut by {outside}");
    }
    assert!(checked > 19_000, "only {checked} characters");
    assert_eq!(cut, CUT_BY_LESS_THAN_A_FORTIETH_OF_THE_FONT_SIZE);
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
