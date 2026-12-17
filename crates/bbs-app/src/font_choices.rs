use gpui::{App, TextSystem, font, px};

use crate::bundled_font;

const ONE_EM: f32 = 1000.0;
const LARGEST_DIFFERENCE: f32 = 1.0;

pub fn aligned_with_the_grid(text_system: &TextSystem) -> Vec<String> {
    let mut families = text_system.all_font_names();
    families.retain(|family| is_aligned(family, text_system));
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

pub fn installed_or_bundled(family: &str, cx: &App) -> String {
    let is_installed = family == bundled_font::FAMILY
        || cx
            .text_system()
            .all_font_names()
            .iter()
            .any(|installed| installed == family);
    if is_installed {
        family.to_owned()
    } else {
        bundled_font::FAMILY.to_owned()
    }
}
