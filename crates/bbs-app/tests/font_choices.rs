use std::time::Instant;

use bbs_app::{bundled_font, font_choices};
use gpui::{TextSystem, font};

const HEADLESS_HAS_NO_FONTS: bool = cfg!(windows);

fn main() {
    let platform = gpui_kit::platform::current_platform(!HEADLESS_HAS_NO_FONTS);
    let text_system = TextSystem::new(platform.text_system());
    text_system
        .add_fonts(vec![bundled_font::DATA.into()])
        .unwrap();
    only_aligned_fonts_are_offered_and_the_bundled_one_is_left_out(&text_system);
    a_font_is_found_by_any_of_its_names(&text_system);
    an_installed_font_is_found_even_when_gpui_falls_back_to_it(&text_system);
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
