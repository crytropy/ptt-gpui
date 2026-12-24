use bbs_screen::{Color, Style};

pub(crate) fn select(style: &mut Style, mut numbers: &[usize]) -> Vec<usize> {
    let mut unsupported = Vec::new();
    while let [number, rest @ ..] = numbers {
        numbers = rest;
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
            code @ (38 | 48 | 58) => {
                unsupported.push(code);
                numbers = after_extended_color(rest);
            }
            code => unsupported.push(code),
        }
    }
    unsupported
}

fn after_extended_color(numbers: &[usize]) -> &[usize] {
    match numbers {
        [5, _, rest @ ..] | [2, _, _, _, rest @ ..] => rest,
        [5 | 2, ..] => &[],
        _ => numbers,
    }
}
