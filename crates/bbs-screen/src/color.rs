#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

impl Color {
    pub const ALL: [Color; 16] = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::White,
        Color::BrightBlack,
        Color::BrightRed,
        Color::BrightGreen,
        Color::BrightYellow,
        Color::BrightBlue,
        Color::BrightMagenta,
        Color::BrightCyan,
        Color::BrightWhite,
    ];

    fn brightened(self) -> Color {
        match self {
            Color::Black => Color::BrightBlack,
            Color::Red => Color::BrightRed,
            Color::Green => Color::BrightGreen,
            Color::Yellow => Color::BrightYellow,
            Color::Blue => Color::BrightBlue,
            Color::Magenta => Color::BrightMagenta,
            Color::Cyan => Color::BrightCyan,
            Color::White => Color::BrightWhite,
            already_bright => already_bright,
        }
    }
}

pub const DEFAULT_BACKGROUND: Color = Color::Black;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub bold: bool,
    pub reverse: bool,
    pub blink: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Style {
    pub(crate) const DEFAULT: Style = Style {
        foreground: Color::White,
        background: DEFAULT_BACKGROUND,
        bold: false,
        reverse: false,
        blink: false,
    };

    pub fn visible_foreground(self) -> Color {
        if self.reverse {
            self.background
        } else {
            self.foreground_with_bold()
        }
    }

    pub fn visible_background(self) -> Color {
        if self.reverse {
            self.foreground_with_bold()
        } else {
            self.background
        }
    }

    fn foreground_with_bold(self) -> Color {
        if self.bold {
            self.foreground.brightened()
        } else {
            self.foreground
        }
    }
}
