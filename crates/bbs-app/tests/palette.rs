use bbs_app::palette::{Palette, pcman_rgb};
use bbs_screen::Color;

#[test]
fn each_palette_is_the_well_known_sixteen_colors_in_ansi_order() {
    let pcman = [
        0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xc0c0c0, 0x808080,
        0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff,
    ];
    let vga = [
        0x000000, 0xaa0000, 0x00aa00, 0xaa5500, 0x0000aa, 0xaa00aa, 0x00aaaa, 0xaaaaaa, 0x555555,
        0xff5555, 0x55ff55, 0xffff55, 0x5555ff, 0xff55ff, 0x55ffff, 0xffffff,
    ];
    let campbell = [
        0x0c0c0c, 0xc50f1f, 0x13a10e, 0xc19c00, 0x0037da, 0x881798, 0x3a96dd, 0xcccccc, 0x767676,
        0xe74856, 0x16c60c, 0xf9f1a5, 0x3b78ff, 0xb4009e, 0x61d6d6, 0xf2f2f2,
    ];
    for (palette, colors) in [
        (Palette::Pcman, pcman),
        (Palette::Vga, vga),
        (Palette::Campbell, campbell),
    ] {
        assert_eq!(Color::ALL.map(|color| palette.rgb(color)), colors);
    }
    assert_eq!(Color::ALL.map(pcman_rgb), pcman);
}
