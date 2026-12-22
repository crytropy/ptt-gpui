use bbs_screen::{COLUMNS, Glyph, Position, ROWS, ScreenModel, Selection};

const ACCOUNT_PROMPT: &str = "請輸入代號";
const PASSWORD_PROMPT: &str = "請輸入您的密碼";
const WRONG_PASSWORD: &str = "密碼不對";

pub(crate) enum AutomaticLogin {
    WaitingForTheConnection { password_name: String },
    SendingTheAccount,
    SendingThePassword,
    WatchingForARefusal,
    Over,
}

pub(crate) fn asks_for_the_account(page: &ScreenModel) -> bool {
    text_before_the_cursor(page).starts_with(ACCOUNT_PROMPT)
}

pub(crate) fn asks_for_the_password(page: &ScreenModel) -> bool {
    text_before_the_cursor(page).starts_with(PASSWORD_PROMPT)
}

pub(crate) fn says_the_password_is_wrong(page: &ScreenModel) -> bool {
    let last = Position {
        row: ROWS - 1,
        column: COLUMNS - 1,
    };
    Selection::between(Position::default(), last)
        .text(page)
        .contains(WRONG_PASSWORD)
}

fn text_before_the_cursor(page: &ScreenModel) -> String {
    let Position { row, column } = page.cursor();
    (0..column)
        .filter_map(|column| match page.cell(Position { row, column }).glyph {
            Glyph::Narrow(character) | Glyph::WideRight(character) => Some(character),
            Glyph::WideLeft(_) => None,
        })
        .collect()
}
