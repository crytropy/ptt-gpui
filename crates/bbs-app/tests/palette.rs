use bbs_app::palette::pcman_rgb;
use bbs_screen::Color;

#[test]
fn the_palette_is_the_pcman_sixteen_colors_in_ansi_order() {
    assert_eq!(
        Color::ALL.map(pcman_rgb),
        [
            0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xc0c0c0,
            0x808080, 0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff,
        ]
    );
}
