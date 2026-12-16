use bbs_screen::{Color, Style};

pub(crate) fn select(style: &mut Style, numbers: &[usize]) -> Vec<usize> {
    let mut unsupported = Vec::new();
    for number in numbers {
        match *number {
            0 => *style = Style::default(),
            1 => style.bold = true,
            5 => style.blink = true,
            7 => style.reverse = true,
            22 => style.bold = false,
            25 => style.blink = false,
            27 => style.reverse = false,
            code @ 30..=37 => style.foreground = Color::ALL[code - 30],
            39 => style.foreground = Style::default().foreground,
            code @ 40..=47 => style.background = Color::ALL[code - 40],
            49 => style.background = Style::default().background,
            code @ 90..=97 => style.foreground = Color::ALL[code - 90 + 8],
            code @ 100..=107 => style.background = Color::ALL[code - 100 + 8],
            code => unsupported.push(code),
        }
    }
    unsupported
}
