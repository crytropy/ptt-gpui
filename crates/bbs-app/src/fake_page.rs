use bbs_screen::{COLUMNS, Color, Position, ScreenModel, Style};

struct PageWriter {
    model: ScreenModel,
    position: Position,
}

impl PageWriter {
    fn move_to(&mut self, row: usize, column: usize) -> &mut Self {
        self.position = Position { row, column };
        self
    }

    fn write(&mut self, text: &str, style: Style) -> &mut Self {
        for character in text.chars() {
            if takes_one_big5_byte(character) {
                self.model.put_narrow(self.position, character, style);
                self.position.column += 1;
            } else {
                self.write_two_colored(character, style, style);
            }
        }
        self
    }

    fn write_two_colored(&mut self, character: char, left: Style, right: Style) -> &mut Self {
        self.model.put_wide(self.position, character, left, right);
        self.position.column += 2;
        self
    }
}

fn takes_one_big5_byte(character: char) -> bool {
    character.is_ascii()
}

fn colors(foreground: Color, background: Color) -> Style {
    Style {
        foreground,
        background,
        ..Style::default()
    }
}

fn ink(foreground: Color) -> Style {
    colors(foreground, Color::Black)
}

fn bold(style: Style) -> Style {
    Style {
        bold: true,
        ..style
    }
}

fn reverse(style: Style) -> Style {
    Style {
        reverse: true,
        ..style
    }
}

pub fn fake_page() -> ScreenModel {
    let plain = Style::default();
    let mut page = PageWriter {
        model: ScreenModel::new(),
        position: Position::default(),
    };

    let title = bold(colors(Color::Yellow, Color::Blue));
    page.write(&" ".repeat(COLUMNS), title)
        .move_to(0, 0)
        .write("【假頁面】", title)
        .move_to(0, 26)
        .write("格子對不對得齊 V-02", title)
        .move_to(0, 64)
        .write("看板《Test》", title);

    page.move_to(1, 0)
        .write(&"0123456789".repeat(8), ink(Color::BrightBlack));
    page.move_to(2, 0)
        .write(
            "中文abc混排123，Hello世界！ g j p q y | fi -> != 龜鬱籲 ",
            plain,
        )
        .write("ㄅㄆㄇあいうアイウ", plain);
    page.move_to(3, 0)
        .write("★☆○●◎◇◆□■△▲▽▼…‥—※→←↑↓", ink(Color::BrightYellow))
        .write("“”‘’·×÷±°αβΩⅣ√∞", ink(Color::BrightCyan));
    page.move_to(4, 0)
        .write(&"0123456789".repeat(8), ink(Color::BrightBlack));

    let tables = [
        ["┌─┬─┐", "╔═╦═╗", "╒═╤═╕", "╓─╥─╖", "╭───╮"],
        ["│中│文│", "║中║文║", "│中│文│", "║中║文║", "│圓角字│"],
        ["├─┼─┤", "╠═╬═╣", "╞═╪═╡", "╟─╫─╢", "│ ╱╲ │"],
        ["│ab│cd│", "║ab║cd║", "│ab│cd│", "║ab║cd║", "│ ╲╱ │"],
        ["└─┴─┘", "╚═╩═╝", "╘═╧═╛", "╙─╨─╜", "╰───╯"],
    ];
    for (line, row_of_tables) in tables.into_iter().enumerate() {
        for (index, part) in row_of_tables.into_iter().enumerate() {
            page.move_to(5 + line, index * 14)
                .write(part, ink(Color::BrightGreen));
        }
    }

    page.move_to(11, 0).write("前景 ", plain);
    for color in Color::ALL {
        page.write("字A ", ink(color));
    }
    page.move_to(12, 0).write("背景 ", plain);
    for color in Color::ALL {
        page.write("字A ", colors(Color::White, color));
    }
    page.move_to(13, 0).write("粗體 ", plain);
    for color in &Color::ALL[..8] {
        page.write("字A ", bold(ink(*color)));
    }
    page.move_to(14, 0).write("反白 ", plain);
    for color in &Color::ALL[..8] {
        page.write("字A ", reverse(ink(*color)));
    }
    for color in &Color::ALL[..8] {
        page.write("字A ", reverse(bold(ink(*color))));
    }

    page.move_to(16, 0).write("雙色 ", plain);
    for (index, character) in "雙色字左右半格各自上色".chars().enumerate() {
        let left = Color::ALL[9 + index % 7];
        let right = Color::ALL[9 + (index + 3) % 7];
        page.write_two_colored(character, ink(left), ink(right));
    }
    page.write("  ", plain);
    for character in "背景也分兩半".chars() {
        page.write_two_colored(
            character,
            colors(Color::BrightWhite, Color::Red),
            colors(Color::BrightYellow, Color::Blue),
        );
    }
    page.write("  ", plain);
    for character in "─┼╬█◢◣╭╯".chars() {
        page.write_two_colored(character, ink(Color::BrightRed), ink(Color::BrightCyan));
    }

    let art = [
        "  ◢██◣  ▁▂▃▄▅▆▇█  ▏▎▍▌▋▊▉█",
        "◢████◣ █▇▆▅▄▃▂▁  ████████  ░▒▓█",
        "◥████◤ ████████  ▔▔▔▔▔▔▔▔",
        "  ◥██◤  ◤◥◣◢◤◥◣◢  ▕▕▕▕████",
    ];
    for (line, text) in art.into_iter().enumerate() {
        page.move_to(18 + line, 2)
            .write(text, ink(Color::BrightMagenta));
    }

    let status = reverse(plain);
    page.move_to(23, 0)
        .write(&" ".repeat(COLUMNS), status)
        .move_to(23, 0)
        .write("  瀏覽 第 1/1 頁 (100%)", status)
        .move_to(23, 54)
        .write("(y)回應(X%)推文(←)離開 ", status);

    page.model.set_cursor(Position {
        row: 23,
        column: 79,
    });
    page.model
}
