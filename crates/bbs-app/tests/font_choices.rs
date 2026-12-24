use std::ops::Range;
use std::time::Instant;

use bbs_app::{bundled_font, font_choices};
use gpui::{TextSystem, font};
use ttf_parser::{Face, Tag};

const HEADLESS_HAS_NO_FONTS: bool = cfg!(windows);
const A_HUNDREDTH_OF_AN_EM: u16 = 10;

fn main() {
    let platform = gpui_kit::platform::current_platform(!HEADLESS_HAS_NO_FONTS);
    let text_system = TextSystem::new(platform.text_system());
    text_system
        .add_fonts(vec![bundled_font::DATA.into()])
        .unwrap();
    only_aligned_fonts_are_offered_and_the_bundled_one_is_left_out(&text_system);
    a_font_is_found_by_any_of_its_names(&text_system);
    an_installed_font_is_found_even_when_gpui_falls_back_to_it(&text_system);
    another_aligned_font_is_offered(&text_system);
    a_font_with_one_character_too_wide_is_left_out(&text_system);
}

fn only_aligned_fonts_are_offered_and_the_bundled_one_is_left_out(text_system: &TextSystem) {
    let installed = text_system.all_font_names();
    let started = Instant::now();
    let offered = font_choices::aligned_besides_the_bundled_one(text_system);
    println!(
        "{} of {} fonts in {:?}: {offered:?}",
        offered.len(),
        installed.len(),
        started.elapsed()
    );
    assert!(installed.iter().any(|name| name == "Arial"));
    for left_out in ["Arial", "Sarasa Mono TC", "等距更紗黑體 TC"] {
        assert!(!offered.iter().any(|name| name == left_out), "{left_out}");
    }
}

fn a_font_is_found_by_any_of_its_names(text_system: &TextSystem) {
    let used = |family| font_choices::installed_or_bundled(family, text_system);
    assert_eq!(used("Arial"), "Arial");
    assert_eq!(used("Sarasa Mono TC"), "Sarasa Mono TC");
    assert_eq!(used("No Such Font"), "Sarasa Mono TC");
    let has_mingliu = text_system
        .all_font_names()
        .iter()
        .any(|name| name == "細明體");
    if has_mingliu {
        assert_eq!(used("細明體"), "細明體");
        assert_eq!(used("MingLiU"), "MingLiU");
    } else {
        println!("skipped: MingLiU is not installed");
    }
}

fn an_installed_font_is_found_even_when_gpui_falls_back_to_it(text_system: &TextSystem) {
    let used_when_missing = text_system.resolve_font(&font("No Such Font"));
    let fallback = text_system.get_font_for_id(used_when_missing).unwrap();
    let family = fallback.family.as_ref();
    println!("GPUI falls back to {family}");
    assert!(
        text_system
            .all_font_names()
            .iter()
            .any(|name| name == family)
    );
    assert_eq!(
        font_choices::installed_or_bundled(family, text_system),
        family
    );
}

fn table_of_the_bundled_font(tag: &[u8; 4]) -> Range<usize> {
    let face = Face::parse(bundled_font::DATA, 0).unwrap();
    let table = face
        .raw_face()
        .table_records
        .into_iter()
        .find(|table| table.tag == Tag::from_bytes(tag))
        .unwrap();
    let start = table.offset as usize;
    start..start + table.length as usize
}

fn bundled_font_renamed(name: &str) -> Vec<u8> {
    let in_the_file =
        |name: &str| -> Vec<u8> { name.encode_utf16().flat_map(u16::to_be_bytes).collect() };
    let mut font = bundled_font::DATA.to_vec();
    let names = &mut font[table_of_the_bundled_font(b"name")];
    for known in ["Sarasa", "等距更紗黑體"] {
        let known = in_the_file(known);
        for start in 0..names.len() - known.len() {
            let found = &mut names[start..start + known.len()];
            if found == known {
                found.copy_from_slice(&in_the_file(name));
            }
        }
    }
    font
}

fn widen(character: char, font: &mut [u8]) {
    let face = Face::parse(bundled_font::DATA, 0).unwrap();
    let glyph = face.glyph_index(character).unwrap();
    let last_width = face.tables().hhea.number_of_metrics - 1;
    let start = table_of_the_bundled_font(b"hmtx").start + 4 * usize::from(glyph.0.min(last_width));
    let width = face.glyph_hor_advance(glyph).unwrap() + A_HUNDREDTH_OF_AN_EM;
    font[start..start + 2].copy_from_slice(&width.to_be_bytes());
}

fn is_among(name: &str, families: &[String]) -> bool {
    families.iter().any(|family| family.starts_with(name))
}

fn another_aligned_font_is_offered(text_system: &TextSystem) {
    let font = bundled_font_renamed("Copy A");
    text_system.add_fonts(vec![font.into()]).unwrap();
    let offered = font_choices::aligned_besides_the_bundled_one(text_system);
    assert!(is_among("Copy A", &offered), "{offered:?}");
}

fn a_font_with_one_character_too_wide_is_left_out(text_system: &TextSystem) {
    for (name, character) in [("Copy B", 'i'), ("Copy C", 'W'), ("Copy D", '中')] {
        let mut font = bundled_font_renamed(name);
        widen(character, &mut font);
        text_system.add_fonts(vec![font.into()]).unwrap();
        assert!(is_among(name, &text_system.all_font_names()), "{name}");
        let offered = font_choices::aligned_besides_the_bundled_one(text_system);
        assert!(!is_among(name, &offered), "{character} in {offered:?}");
    }
}
