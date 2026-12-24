use gpui::{TextSystem, font, px};

use crate::bundled_font;

const NOT_INSTALLED: &str = "ptt-gpui-font-that-is-not-installed";
const ONE_EM: f32 = 1000.0;
const LARGEST_DIFFERENCE: f32 = 1.0;

pub fn aligned_besides_the_bundled_one(text_system: &TextSystem) -> Vec<String> {
    let mut families = text_system.all_font_names();
    families.retain(|family| {
        !bundled_font::ALL_FAMILY_NAMES.contains(&family.as_str())
            && is_aligned(family, text_system)
    });
    families
}

fn is_aligned(family: &str, text_system: &TextSystem) -> bool {
    let font_id = text_system.resolve_font(&font(family.to_owned()));
    [('i', 0.5), ('W', 0.5), ('中', 1.0)]
        .into_iter()
        .all(|(character, ems)| {
            text_system
                .advance(font_id, px(ONE_EM), character)
                .is_ok_and(|advance| {
                    (f32::from(advance.width) - ems * ONE_EM).abs() <= LARGEST_DIFFERENCE
                })
        })
}

pub fn is_installed(family: &str, text_system: &TextSystem) -> bool {
    let id_of = |family: &str| text_system.resolve_font(&font(family.to_owned()));
    let (chosen, fallback) = (id_of(family), id_of(NOT_INSTALLED));
    let is_the_fallback = || {
        text_system
            .get_font_for_id(fallback)
            .is_some_and(|font| font.family == family)
    };
    chosen != fallback || is_the_fallback()
}

pub fn installed_or_bundled(family: &str, text_system: &TextSystem) -> String {
    if is_installed(family, text_system) {
        family.to_owned()
    } else {
        tracing::error!("the chosen font is not installed, so the bundled one is used");
        bundled_font::FAMILY.to_owned()
    }
}
