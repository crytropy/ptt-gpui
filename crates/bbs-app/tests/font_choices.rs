use std::time::Instant;

use bbs_app::{bundled_font, font_choices};
use gpui::TextSystem;

const HEADLESS_HAS_NO_FONTS: bool = cfg!(windows);

fn main() {
    only_fonts_whose_wide_characters_are_twice_as_wide_are_offered();
}

fn only_fonts_whose_wide_characters_are_twice_as_wide_are_offered() {
    let is_headless = !HEADLESS_HAS_NO_FONTS;
    let platform = gpui_kit::platform::current_platform(is_headless);
    let text_system = TextSystem::new(platform.text_system());
    text_system
        .add_fonts(vec![bundled_font::DATA.into()])
        .unwrap();
    let installed = text_system.all_font_names();
    let started = Instant::now();
    let offered = font_choices::aligned_with_the_grid(&text_system);
    println!(
        "{} of {} fonts in {:?}: {offered:?}",
        offered.len(),
        installed.len(),
        started.elapsed()
    );
    let has = |names: &[String], wanted: &str| names.iter().any(|name| name == wanted);
    assert!(has(&installed, "Arial"));
    assert!(has(&offered, bundled_font::FAMILY));
    assert!(!has(&offered, "Arial"));
}
