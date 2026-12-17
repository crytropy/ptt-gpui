use bbs_screen::Color;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Palette {
    #[default]
    Pcman,
    Vga,
    Campbell,
}

const CONTRAST_OFFSET: f32 = 0.05;
const DISPLAY_GAMMA: f32 = 2.2;
const VGA: [u32; 16] = [
    0x000000, 0xaa0000, 0x00aa00, 0xaa5500, 0x0000aa, 0xaa00aa, 0x00aaaa, 0xaaaaaa, 0x555555,
    0xff5555, 0x55ff55, 0xffff55, 0x5555ff, 0xff55ff, 0x55ffff, 0xffffff,
];
const CAMPBELL: [u32; 16] = [
    0x0c0c0c, 0xc50f1f, 0x13a10e, 0xc19c00, 0x0037da, 0x881798, 0x3a96dd, 0xcccccc, 0x767676,
    0xe74856, 0x16c60c, 0xf9f1a5, 0x3b78ff, 0xb4009e, 0x61d6d6, 0xf2f2f2,
];

impl Palette {
    pub const ALL: [Self; 3] = [Self::Pcman, Self::Vga, Self::Campbell];

    pub fn rgb(self, color: Color) -> u32 {
        match self {
            Self::Pcman => pcman_rgb(color),
            Self::Vga => VGA[ansi_index(color)],
            Self::Campbell => CAMPBELL[ansi_index(color)],
        }
    }

    pub fn black_or_white_against(self, background: Color) -> Color {
        let lightness = |color| self.luminance(color) + CONTRAST_OFFSET;
        let behind = lightness(background);
        let white_stands_out_more =
            lightness(Color::BrightWhite) / behind > behind / lightness(Color::Black);
        if white_stands_out_more {
            Color::BrightWhite
        } else {
            Color::Black
        }
    }

    fn luminance(self, color: Color) -> f32 {
        let [_, red, green, blue] = self.rgb(color).to_be_bytes();
        let linear = |channel: u8| (f32::from(channel) / 255.0).powf(DISPLAY_GAMMA);
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }
}

fn ansi_index(color: Color) -> usize {
    Color::ALL
        .iter()
        .position(|listed| *listed == color)
        .expect("every color is listed")
}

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
