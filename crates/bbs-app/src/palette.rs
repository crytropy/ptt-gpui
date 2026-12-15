use bbs_screen::Color;

pub fn pcman_rgb(color: Color) -> u32 {
    match color {
        Color::Black => 0x000000,
        Color::Red => 0x800000,
        Color::Green => 0x008000,
        Color::Yellow => 0x808000,
        Color::Blue => 0x000080,
        Color::Magenta => 0x800080,
        Color::Cyan => 0x008080,
        Color::White => 0xc0c0c0,
        Color::BrightBlack => 0x808080,
        Color::BrightRed => 0xff0000,
        Color::BrightGreen => 0x00ff00,
        Color::BrightYellow => 0xffff00,
        Color::BrightBlue => 0x0000ff,
        Color::BrightMagenta => 0xff00ff,
        Color::BrightCyan => 0x00ffff,
        Color::BrightWhite => 0xffffff,
    }
}
