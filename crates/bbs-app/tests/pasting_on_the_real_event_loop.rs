use std::process::exit;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bbs_app::destination::Destination;
use bbs_app::pasted_text::{BYTES_PER_PIECE, text_to_paste};
use bbs_app::session::{ConnectionStatus, Session};
use bbs_app::site::{Encoding, Site};
use bbs_app::upstream::PAUSE_BETWEEN_PIECES;
use bbs_net::ConnectOptions;
use bbs_net::recording::Recording;
use bbs_net::test_support::FakeServer;
use gpui::{AppContext, Application, AsyncApp};

const LINES: usize = 300;
const TICK: Duration = Duration::from_millis(5);
const WHOLE_TEST_TIMEOUT: Duration = Duration::from_secs(120);
const JITTER_OF_THE_FIRST_ARRIVAL: Duration = Duration::from_millis(500);

#[cfg(windows)]
fn application() -> Application {
    gpui_kit::application()
}

#[cfg(not(windows))]
fn application() -> Application {
    gpui_kit::platform::headless()
}

async fn paste_thousands_of_bytes(cx: &mut AsyncApp) {
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let site = FakeServer::start_answering(Recording::default(), {
        let arrivals = arrivals.clone();
        move |bytes| {
            arrivals
                .lock()
                .unwrap()
                .push((Instant::now(), bytes.to_vec()));
            Vec::new()
        }
    });
    let destination = Destination {
        options: ConnectOptions::new(site.endpoint()),
        site: Site::ptt(),
    };
    let session = cx.new(|cx| Session::start(destination, cx));
    while session.read_with(cx, |session, _| session.status()) != ConnectionStatus::Connected {
        cx.background_executor().timer(TICK).await;
    }

    let (mut text, mut expected) = (String::new(), Vec::new());
    for line in 0..LINES {
        text.push_str(&format!("{line} 中文\r\n"));
        expected.extend(format!("{line} ").bytes());
        expected.extend(b"\xa4\xa4\xa4\xe5\r");
    }
    session.update(cx, |session, cx| {
        session.paste(&text_to_paste(&text, Encoding::Big5Uao).bytes, cx);
    });
    while site.upstream().len() < expected.len() {
        cx.background_executor().timer(TICK).await;
    }
    cx.background_executor()
        .timer(PAUSE_BETWEEN_PIECES * 4)
        .await;
    assert_eq!(
        site.upstream().escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );

    let arrivals = arrivals.lock().unwrap();
    let longest = arrivals.iter().map(|(_, bytes)| bytes.len()).max().unwrap();
    assert!(longest <= BYTES_PER_PIECE, "{longest} bytes came at once");
    let pauses = arrivals.len() as u32 - 1;
    let took = arrivals[arrivals.len() - 1].0 - arrivals[0].0;
    let fastest_allowed = PAUSE_BETWEEN_PIECES * pauses - JITTER_OF_THE_FIRST_ARRIVAL;
    assert!(
        took >= fastest_allowed,
        "{pauses} pauses took only {took:?}"
    );
    println!(
        "{} bytes arrived in {} pieces of at most {longest} bytes in {took:?}: {:.0} bytes a second",
        expected.len(),
        arrivals.len(),
        expected.len() as f64 / took.as_secs_f64()
    );
}

fn main() {
    std::thread::spawn(|| {
        std::thread::sleep(WHOLE_TEST_TIMEOUT);
        eprintln!("FAILED: still running after {WHOLE_TEST_TIMEOUT:?}");
        exit(1);
    });
    application().run(|cx| {
        cx.spawn(async move |cx| {
            paste_thousands_of_bytes(cx).await;
            exit(0);
        })
        .detach();
    });
    eprintln!("FAILED: the event loop ended before the test did");
    exit(1);
}
