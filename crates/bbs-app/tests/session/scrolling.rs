use std::sync::Mutex;

use bbs_codec::Decoder;
use bbs_net::ConnectOptions;
use bbs_net::test_support::FakeServer;
use bbs_screen::ScreenModel;
use gpui::TestAppContext;

use crate::{Client, script};

const LAST_LINE: usize = 60;
const LINES_ON_A_PAGE: usize = 23;
const STATUS_ROW: usize = 24;

#[derive(Clone, Copy)]
enum Scrolling {
    WholeGridLikePttbbs,
    RegionAboveTheStatusRow,
}

fn line(number: usize) -> Vec<u8> {
    let mut line = format!("\x1b[1;3{}m{number:02}\x1b[m ", number % 8).into_bytes();
    line.extend(b"\xa4\xa4\xa4\xe5".repeat(number % 5));
    line
}

fn status(top: usize) -> Vec<u8> {
    let bottom = top + LINES_ON_A_PAGE - 1;
    format!("\x1b[{STATUS_ROW};1H\x1b[34;46m lines {top:02}~{bottom:02} \x1b[m\x1b[K").into_bytes()
}

fn whole_page(top: usize) -> Vec<u8> {
    let mut page = b"\x1b[m\x1b[H\x1b[2J".to_vec();
    for row in 1..=LINES_ON_A_PAGE {
        page.extend(format!("\x1b[{row};1H").into_bytes());
        page.extend(line(top + row - 1));
    }
    page.extend(status(top));
    page
}

fn one_line_down(scrolling: Scrolling, top: usize) -> Vec<u8> {
    let mut bytes = match scrolling {
        Scrolling::WholeGridLikePttbbs => b"\x1b[24;1H\x1b[K\x1b[24;1H\n\x1b[K\x1b[23;1H".to_vec(),
        Scrolling::RegionAboveTheStatusRow => b"\x1b[1;23r\x1b[23;1H\n\x1b[r\x1b[23;1H".to_vec(),
    };
    bytes.extend(line(top + LINES_ON_A_PAGE - 1));
    bytes.extend(status(top));
    bytes
}

fn one_line_up(scrolling: Scrolling, top: usize) -> Vec<u8> {
    let mut bytes = match scrolling {
        Scrolling::WholeGridLikePttbbs => b"\x1b[24;1H\x1b[J\x1b[1;1H\x1bM\x1b[1;1H".to_vec(),
        Scrolling::RegionAboveTheStatusRow => b"\x1b[1;23r\x1b[1;1H\x1bM\x1b[r\x1b[1;1H".to_vec(),
    };
    bytes.extend(line(top));
    bytes.extend(status(top));
    bytes
}

fn article_site(scrolling: Scrolling) -> FakeServer {
    let top = Mutex::new(1);
    FakeServer::start_answering(script(&[(0, &whole_page(1))]), move |key| {
        let mut top = top.lock().unwrap();
        let last_top = LAST_LINE - LINES_ON_A_PAGE + 1;
        match key {
            b"\x1b[B" if *top < last_top => {
                *top += 1;
                one_line_down(scrolling, *top)
            }
            b"\x1b[A" if *top > 1 => {
                *top -= 1;
                one_line_up(scrolling, *top)
            }
            b"\x1b[6~" => {
                *top = (*top + LINES_ON_A_PAGE - 1).min(last_top);
                whole_page(*top)
            }
            b"\x1b[5~" => {
                *top = (*top).saturating_sub(LINES_ON_A_PAGE - 1).max(1);
                whole_page(*top)
            }
            b"\x1b[4~" => {
                *top = last_top;
                whole_page(*top)
            }
            b"\x1b[1~" => {
                *top = 1;
                whole_page(*top)
            }
            _ => Vec::new(),
        }
    })
}

fn text_and_colors_of(top: usize) -> String {
    let mut model = ScreenModel::new();
    for event in Decoder::new().decode(&whole_page(top)) {
        model.apply(event);
    }
    model.snapshot()
}

fn read_up_and_down(scrolling: Scrolling, cx: &mut TestAppContext) {
    let site = article_site(scrolling);
    let mut client = Client::open(ConnectOptions::new(site.endpoint()), cx);
    client.wait_for_page_with("lines 01~23");
    for (key, top) in [
        ("down", 2),
        ("down", 3),
        ("down", 4),
        ("up", 3),
        ("up", 2),
        ("down", 3),
        ("pagedown", 25),
        ("up", 24),
        ("down", 25),
        ("end", 38),
        ("up", 37),
        ("pageup", 15),
        ("down", 16),
        ("home", 1),
        ("down", 2),
    ] {
        client.cx.simulate_keystrokes(key);
        client.wait_for_page_with(&format!("lines {top:02}~"));
        assert_eq!(client.page(), text_and_colors_of(top), "{key} to {top}");
    }
}

#[gpui::test]
fn an_article_scrolls_the_way_pttbbs_does_it(cx: &mut TestAppContext) {
    read_up_and_down(Scrolling::WholeGridLikePttbbs, cx);
}

#[gpui::test]
fn an_article_scrolls_inside_a_scroll_region(cx: &mut TestAppContext) {
    read_up_and_down(Scrolling::RegionAboveTheStatusRow, cx);
}
