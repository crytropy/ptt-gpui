use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use bbs_app::paint_plan::{CellMetrics, PaintPlan, Visible};
use bbs_app::{bundled_font, fake_page::fake_page, palette::Palette};
use bbs_codec::Decoder;
use bbs_screen::{COLUMNS, Glyph, Position, ROWS, ScreenModel, Style};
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

const INK_ABOVE_THE_BASELINE: i16 = 862;
const INK_BELOW_THE_BASELINE: i16 = 223;

fn ink_above_and_below_the_baseline(face: &Face, character: char) -> Option<(i16, i16)> {
    let ink = face.glyph_bounding_box(face.glyph_index(character)?)?;
    Some((ink.y_max, -ink.y_min))
}

fn is_a_big5_chinese_character(character: char) -> bool {
    let Ok(bytes) = bbs_codec::encode(&character.to_string()) else {
        return false;
    };
    let [lead, trail] = bytes[..] else {
        return false;
    };
    let code = u16::from_be_bytes([lead, trail]);
    (0xa440..=0xc67e).contains(&code) || (0xc940..=0xf9d5).contains(&code)
}

#[test]
fn a_line_is_just_high_enough_for_ascii_and_chinese_characters() {
    let face = face();
    let chinese: Vec<char> = ('\u{3400}'..='\u{ffff}')
        .filter(|character| is_a_big5_chinese_character(*character))
        .collect();
    assert!(chinese.len() > 13_000, "only {}", chinese.len());
    let (above, below): (Vec<i16>, Vec<i16>) = ('!'..='~')
        .chain(chinese)
        .filter_map(|character| ink_above_and_below_the_baseline(&face, character))
        .unzip();
    assert_eq!(above.into_iter().max(), Some(INK_ABOVE_THE_BASELINE));
    assert_eq!(below.into_iter().max(), Some(INK_BELOW_THE_BASELINE));
    assert_eq!(bundled_font::ABOVE_BASELINE_PER_EM, 0.862);
    assert_eq!(bundled_font::BELOW_BASELINE_PER_EM, 0.223);
}

const CUT_BY_AT_MOST_AN_EIGHTH_OF_THE_FONT_SIZE: &str = "\
    ®ÀÁÂÃÄÅÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝǖǘǚǜˏЁЙỲ\u{212b}◘◙㋌㎎㎏㎡㎥㏒\u{e0ae}\u{e0af}\
    \u{e0b0}\u{e0b1}\u{e0b2}\u{e0b3}\u{e0b4}\u{e0b5}\u{e0b6}\u{e0b7}\
    \u{e0b8}\u{e0b9}\u{e0ba}\u{e0bb}\u{e0bc}\u{e0bd}\u{e0be}\u{e0bf}︳︴＂＄＇＾\
    ｀ｇｊｐｑｙ｜￣￨";

const LINES_AND_BLOCKS: RangeInclusive<char> = '\u{2500}'..='\u{259f}';

fn drawn_by_the_font(characters: &[char]) -> Vec<char> {
    characters
        .chunks(ROWS * COLUMNS / 2)
        .flat_map(|on_one_page| {
            let mut page = ScreenModel::new();
            for (index, character) in on_one_page.iter().enumerate() {
                let position = Position {
                    row: index * 2 / COLUMNS,
                    column: index * 2 % COLUMNS,
                };
                page.put_wide(position, *character, Style::default(), Style::default());
            }
            let metrics = CellMetrics::fitting(None, 960, 720);
            PaintPlan::new(Palette::default(), &page, metrics, Visible::EVERYTHING).text_runs
        })
        .flat_map(|run| run.characters)
        .map(|placed| placed.character)
        .collect()
}

#[test]
fn every_character_a_site_can_send_fits_its_cells_except_accented_capitals_and_some_symbols() {
    let face = face();
    let sent_by_a_site: Vec<char> = (' '..='\u{ffff}')
        .filter(|character| bbs_codec::encode(&character.to_string()).is_ok())
        .collect();
    let mut checked = 0;
    let mut cut = String::new();
    for character in drawn_by_the_font(&sent_by_a_site) {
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
            ink.y_max - INK_ABOVE_THE_BASELINE,
            -INK_BELOW_THE_BASELINE - ink.y_min,
        ]
        .into_iter()
        .max()
        .unwrap();
        if outside > 0 && !LINES_AND_BLOCKS.contains(&character) {
            cut.push(character);
        }
        assert!(outside <= 125, "{character:?} is cut by {outside}");
    }
    assert!(checked > 19_000, "only {checked} characters");
    assert_eq!(cut, CUT_BY_AT_MOST_AN_EIGHTH_OF_THE_FONT_SIZE);
}

fn has_a_big5_code_of_its_own(character: char) -> bool {
    let Ok(bytes) = bbs_codec::encode(&character.to_string()) else {
        return false;
    };
    let mut page = ScreenModel::new();
    for event in Decoder::new().decode(&bytes) {
        page.apply(event);
    }
    page.cell(Position { row: 0, column: 0 }).glyph == Glyph::WideLeft(character)
}

#[test]
fn the_font_draws_no_line_or_block_of_big5_except_the_dashed_one() {
    let in_big5: Vec<char> = LINES_AND_BLOCKS
        .filter(|character| has_a_big5_code_of_its_own(*character))
        .collect();
    assert!(in_big5.len() > 60, "only {in_big5:?}");
    assert_eq!(drawn_by_the_font(&in_big5), ['╎']);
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
