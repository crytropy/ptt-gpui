mod sites;

use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;

use bbs_app::{
    destination::Destination,
    following_settings::{grid_follows, next_connection_follows},
    grid_view::GridView,
    look::Look,
    palette::Palette,
    passwords::Passwords,
    passwords_in_memory::PasswordsInMemory,
    session::Session,
    settings::Settings,
    settings_page::{PROBLEM, SETTINGS_BUTTON, SITES_BUTTON},
    settings_store::{Problem, SettingsStore},
    site::{ConnectionKind, Encoding, Site},
    typing_trial::TypingTrial,
};
use bbs_net::ConnectOptions;
use bbs_net::recording::Recording;
use bbs_net::test_support::FakeServer;
use gpui::{AppContext, Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_kit::base::Root;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use tempfile::TempDir;

struct Program<'a> {
    _folder: TempDir,
    path: PathBuf,
    store: Entity<SettingsStore>,
    trial: Entity<TypingTrial>,
    grid: Entity<GridView>,
    kept: PasswordsInMemory,
    cx: &'a mut VisualTestContext,
}

impl<'a> Program<'a> {
    fn start(cx: &'a mut TestAppContext) -> Self {
        Self::start_with(None, true, cx)
    }

    fn start_with(contents: Option<&str>, may_blink: bool, cx: &'a mut TestAppContext) -> Self {
        let kept = PasswordsInMemory::default();
        let passwords = Passwords::kept_in(kept.clone());
        Self::start_keeping(kept, passwords, contents, may_blink, cx)
    }

    fn start_keeping(
        kept: PasswordsInMemory,
        passwords: Passwords,
        contents: Option<&str>,
        may_blink: bool,
        cx: &'a mut TestAppContext,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.toml");
        if let Some(contents) = contents {
            fs::write(&path, contents).unwrap();
        }
        cx.update(gpui_kit::init);
        let store = cx.new(|_| SettingsStore::open(Some(path.clone())));
        let passwords = cx.new(|_| passwords);
        let mut trial = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let opened =
                cx.new(|cx| TypingTrial::new(window, cx).with_settings(store.clone(), passwords));
            grid_follows(&opened.read(cx).grid().clone(), &store, may_blink, cx);
            trial = Some(opened.clone());
            Root::new(opened, window, cx)
        });
        cx.simulate_resize(size(px(1000.0), px(800.0)));
        let trial = trial.unwrap();
        let grid = trial.read_with(cx, |trial, _| trial.grid().clone());
        Self {
            _folder: folder,
            path,
            store,
            trial,
            grid,
            kept,
            cx,
        }
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| window.render_frame(cx));
        self.cx.run_until_parked();
    }

    fn open_settings(&mut self) {
        self.open_with(SETTINGS_BUTTON);
    }

    fn open_sites(&mut self) {
        self.open_with(SITES_BUTTON);
    }

    fn open_with(&mut self, button: &'static str) {
        self.draw();
        let button = self.cx.debug_bounds(button).expect("a button");
        self.cx.simulate_click(button.center(), Modifiers::none());
        std::thread::sleep(std::time::Duration::from_millis(400));
        self.draw();
    }

    fn click(&mut self, label: &str) {
        self.draw();
        let at = self.cx.update(|window, _| {
            let Some(element) = window.try_find_by_label(label) else {
                let labels: Vec<_> = window
                    .elements()
                    .iter()
                    .filter_map(|element| element.label().map(str::to_owned))
                    .collect();
                panic!("no {label:?} among {labels:?}");
            };
            element.bounds().center()
        });
        self.cx.simulate_click(at, Modifiers::none());
        self.draw();
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.draw();
    }

    fn click_on(&mut self, id: &'static str) {
        self.draw();
        self.cx.update(|window, cx| window.click(id, cx));
        self.draw();
    }

    fn type_into(&mut self, field: &'static str, text: &str) {
        self.click_on(field);
        self.press("secondary-a");
        self.cx.simulate_input(text);
        self.draw();
    }

    fn labels(&mut self) -> Vec<String> {
        self.draw();
        self.cx.update(|window, _| {
            let elements = window.elements();
            let labels = elements.iter().filter_map(|element| element.label());
            labels.map(str::to_owned).collect()
        })
    }

    fn settings(&self) -> Settings {
        self.store
            .read_with(self.cx, |store, _| store.settings().clone())
    }

    fn after_a_restart(&mut self) -> Settings {
        let path = self.path.clone();
        let store = self.cx.new(|_| SettingsStore::open(Some(path)));
        store.read_with(self.cx, |store, _| store.settings().clone())
    }

    fn look(&self) -> Look {
        self.grid.read_with(self.cx, |grid, _| grid.look().clone())
    }
}

#[gpui::test]
fn a_chosen_palette_and_font_size_reach_the_grid_and_are_there_after_a_restart(
    cx: &mut TestAppContext,
) {
    let mut program = Program::start(cx);
    program.open_settings();
    program.click("色盤: PCMan");
    program.click("VGA");
    program.click("字級: 跟著視窗大小");
    program.click("18");
    let expected = Look {
        palette: Palette::Vga,
        font_size: Some(18),
        ..Look::default()
    };
    assert_eq!(program.look(), expected);
    let restarted = program.after_a_restart();
    assert_eq!(restarted, program.settings());
    assert_eq!(
        (restarted.palette, restarted.font.size),
        (Palette::Vga, Some(18))
    );

    program.click("字級: 18");
    program.click("跟著視窗大小");
    assert_eq!(program.look().font_size, None);
    assert_eq!(program.after_a_restart().font.size, None);
}

#[gpui::test]
fn cursor_blinking_is_switched_on_and_off(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_settings();
    for blinks in [false, true] {
        program.click("游標閃爍");
        assert_eq!(program.after_a_restart().cursor_blinks, blinks);
        program
            .cx
            .executor()
            .advance_clock(bbs_app::blinking::BLINK_INTERVAL);
        program.cx.run_until_parked();
        let is_shown = program
            .grid
            .read_with(program.cx, |grid, _| grid.visible().cursor);
        assert_eq!(is_shown, !blinks);
    }
}

#[gpui::test]
fn a_cursor_kept_steady_from_the_command_line_ignores_the_settings(cx: &mut TestAppContext) {
    let program = Program::start_with(None, false, cx);
    program
        .cx
        .executor()
        .advance_clock(bbs_app::blinking::BLINK_INTERVAL);
    program.cx.run_until_parked();
    assert!(program.settings().cursor_blinks);
    let visible = program
        .grid
        .read_with(program.cx, |grid, _| grid.visible().cursor);
    assert!(visible);
}

#[gpui::test]
fn a_font_that_is_gone_is_drawn_with_the_bundled_one_and_can_be_replaced(cx: &mut TestAppContext) {
    let mut program = Program::start_with(Some("[font]\nfamily = \"Long Gone\""), true, cx);
    assert_eq!(program.look(), Look::default());
    program.open_settings();
    program.click("字型: Long Gone（沒有安裝，現在用內附的）");
    program.click("更紗等寬黑體 TC（內附）");
    assert_eq!(program.after_a_restart(), Settings::default());
}

#[gpui::test]
fn typing_goes_to_the_page_while_it_is_open_and_back_to_the_grid_after(cx: &mut TestAppContext) {
    let mut program = Program::start(cx);
    program.open_settings();
    program.press("a up ctrl-x");
    let sent = |program: &Program| {
        program
            .trial
            .read_with(program.cx, |trial, _| trial.sent_in_hex())
    };
    assert_eq!(sent(&program), "");
    program.press("escape");
    let focus = program
        .grid
        .read_with(program.cx, |grid, cx| grid.focus_handle(cx));
    assert!(program.cx.update(|window, _| focus.is_focused(window)));
    program.press("a");
    assert_eq!(sent(&program), "61");
}

#[gpui::test]
fn a_broken_file_is_mentioned_until_a_setting_is_changed(cx: &mut TestAppContext) {
    let mut program = Program::start_with(Some("palette = "), true, cx);
    program.open_settings();
    assert!(program.cx.debug_bounds(PROBLEM).is_some());
    program.click("色盤: PCMan");
    program.click("VGA");
    assert!(program.cx.debug_bounds(PROBLEM).is_none());
    assert_eq!(program.after_a_restart().palette, Palette::Vga);
}

#[gpui::test]
fn choosing_what_is_already_chosen_leaves_a_broken_file_alone(cx: &mut TestAppContext) {
    let mut program = Program::start_with(Some("palette = "), true, cx);
    program.open_settings();
    program.click("色盤: PCMan");
    program.click("PCMan");
    assert!(program.cx.debug_bounds(PROBLEM).is_some());
    assert_eq!(fs::read_to_string(&program.path).unwrap(), "palette = ");
}

#[gpui::test]
fn settings_that_cannot_be_saved_are_mentioned_and_leave_the_file_as_it_was(
    cx: &mut TestAppContext,
) {
    let mut program = Program::start_with(Some("palette = \"vga\""), true, cx);
    let in_the_way = program.path.with_file_name("settings.toml.new");
    fs::create_dir(&in_the_way).unwrap();
    program.open_settings();
    assert!(program.cx.debug_bounds(PROBLEM).is_none());
    program.click("色盤: VGA");
    program.click("PCMan");
    assert!(program.cx.debug_bounds(PROBLEM).is_some());
    assert_eq!(program.look().palette, Palette::Pcman);
    let file = fs::read_to_string(&program.path).unwrap();
    assert_eq!(file, "palette = \"vga\"");

    fs::remove_dir(&in_the_way).unwrap();
    program.click("色盤: PCMan");
    program.click("Campbell（Windows 終端機）");
    assert!(program.cx.debug_bounds(PROBLEM).is_none());
    assert_eq!(program.after_a_restart().palette, Palette::Campbell);
}

#[gpui::test]
fn without_a_place_to_save_the_settings_still_work(cx: &mut TestAppContext) {
    let store = cx.new(|_| SettingsStore::open(None));
    store.update(cx, |store, cx| {
        store.change(|settings| settings.palette = Palette::Vga, cx);
    });
    store.read_with(cx, |store, _| {
        assert_eq!(store.settings().palette, Palette::Vga);
        assert!(store.problem().is_some());
    });
}

struct TwoWindows {
    _folder: TempDir,
    path: PathBuf,
    stores: [Entity<SettingsStore>; 2],
}

impl TwoWindows {
    fn on(contents: Option<&str>, cx: &mut TestAppContext) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.toml");
        if let Some(contents) = contents {
            fs::write(&path, contents).unwrap();
        }
        let stores = [(); 2].map(|()| {
            let path = path.clone();
            cx.new(|_| SettingsStore::open(Some(path)))
        });
        Self {
            _folder: folder,
            path,
            stores,
        }
    }

    fn change(&self, window: usize, change: impl FnOnce(&mut Settings), cx: &mut TestAppContext) {
        self.stores[window].update(cx, |store, cx| store.change(change, cx));
    }

    fn assert_saved_and_shown(&self, window: usize, expected: &Settings, cx: &mut TestAppContext) {
        let path = self.path.clone();
        let saved = cx.new(|_| SettingsStore::open(Some(path)));
        for store in [&saved, &self.stores[window]] {
            store.read_with(cx, |store, _| {
                assert_eq!((store.settings(), store.problem()), (expected, None));
            });
        }
    }
}

#[gpui::test]
fn a_change_in_one_window_keeps_what_another_window_saved_meanwhile(cx: &mut TestAppContext) {
    let windows = TwoWindows::on(None, cx);
    let added = Site::websocket("wss://example.invalid/bbs").unwrap();
    windows.change(1, |settings| settings.put_site(None, added.clone()), cx);
    windows.change(1, |settings| settings.palette = Palette::Vga, cx);
    windows.change(
        0,
        |settings| settings.connect_first_to(&Site::ptt_ssh()),
        cx,
    );
    let expected = Settings {
        palette: Palette::Vga,
        sites: vec![Site::ptt_ssh(), Site::ptt(), added],
        ..Settings::default()
    };
    windows.assert_saved_and_shown(0, &expected, cx);
}

#[gpui::test]
fn choosing_what_another_window_already_saved_shows_the_rest_of_it_too(cx: &mut TestAppContext) {
    let windows = TwoWindows::on(None, cx);
    let shown = cx.new(|_| Settings::default());
    cx.update(|cx| {
        shown.update(cx, |_, cx| {
            cx.observe(&windows.stores[0], |shown, store, cx| {
                *shown = store.read(cx).settings().clone();
            })
            .detach();
        });
    });
    let expected = Settings {
        cursor_blinks: false,
        palette: Palette::Vga,
        ..Settings::default()
    };
    windows.change(1, |settings| *settings = expected.clone(), cx);
    windows.change(0, |settings| settings.palette = Palette::Vga, cx);
    cx.run_until_parked();
    shown.read_with(cx, |shown, _| assert_eq!(*shown, expected));
}

#[gpui::test]
fn an_address_added_in_both_windows_is_listed_once(cx: &mut TestAppContext) {
    let windows = TwoWindows::on(None, cx);
    let [first, second] = Encoding::ALL.map(|encoding| {
        let address = "wss://example.invalid/bbs";
        Site::new(ConnectionKind::Websocket, encoding, address).unwrap()
    });
    windows.change(1, |settings| settings.put_site(None, first), cx);
    windows.change(0, |settings| settings.put_site(None, second.clone()), cx);
    let expected = Settings {
        sites: vec![Site::ptt(), Site::ptt_ssh(), second],
        ..Settings::default()
    };
    windows.assert_saved_and_shown(0, &expected, cx);
}

#[gpui::test]
fn a_file_corrected_by_hand_meanwhile_is_used_and_not_set_aside(cx: &mut TestAppContext) {
    for broken in [
        "palette = ",
        "[[sites]]\naddress = \"ws://example.invalid\"",
    ] {
        let windows = TwoWindows::on(Some(broken), cx);
        windows.stores[0].read_with(cx, |store, _| assert!(store.problem().is_some()));
        let corrected = "[[sites]]\naddress = \"wss://example.invalid\"";
        fs::write(&windows.path, corrected).unwrap();
        let mut expected = Settings {
            sites: vec![Site::websocket("wss://example.invalid").unwrap()],
            ..Settings::default()
        };
        for palette in [Palette::default(), Palette::Vga] {
            windows.change(0, |settings| settings.palette = palette, cx);
            expected.palette = palette;
            windows.assert_saved_and_shown(0, &expected, cx);
        }
        let set_aside = windows.path.with_file_name("settings.broken.toml");
        assert!(!set_aside.exists(), "{broken}");
    }
}

#[gpui::test]
fn a_file_broken_or_deleted_meanwhile_does_not_take_the_settings_away(cx: &mut TestAppContext) {
    for broken in [Some("palette = "), None] {
        let windows = TwoWindows::on(Some("cursor_blinks = false"), cx);
        match broken {
            Some(broken) => fs::write(&windows.path, broken).unwrap(),
            None => fs::remove_file(&windows.path).unwrap(),
        }
        windows.change(0, |settings| settings.palette = Palette::Vga, cx);
        let expected = Settings {
            cursor_blinks: false,
            palette: Palette::Vga,
            ..Settings::default()
        };
        windows.assert_saved_and_shown(0, &expected, cx);
        let set_aside = windows.path.with_file_name("settings.broken.toml");
        assert_eq!(fs::read_to_string(set_aside).ok().as_deref(), broken);
    }
}

#[gpui::test]
fn a_change_that_could_not_be_saved_is_saved_with_the_next_one(cx: &mut TestAppContext) {
    let windows = TwoWindows::on(None, cx);
    windows.change(0, |settings| settings.cursor_blinks = false, cx);
    let in_the_way = windows.path.with_file_name("settings.toml.new");
    fs::create_dir(&in_the_way).unwrap();
    windows.change(0, |settings| settings.palette = Palette::Vga, cx);
    let problem = windows.stores[0].read_with(cx, |store, _| store.problem());
    assert_eq!(problem, Some(Problem::NotSaved));

    fs::remove_dir(&in_the_way).unwrap();
    windows.change(0, |settings| settings.font.size = Some(18), cx);
    let mut expected = Settings {
        cursor_blinks: false,
        palette: Palette::Vga,
        ..Settings::default()
    };
    expected.font.size = Some(18);
    windows.assert_saved_and_shown(0, &expected, cx);
}

#[gpui::test]
fn a_file_that_could_not_be_read_for_a_moment_is_not_set_aside(cx: &mut TestAppContext) {
    let windows = TwoWindows::on(Some("cursor_blinks = false"), cx);
    let elsewhere = windows.path.with_file_name("elsewhere.toml");
    fs::rename(&windows.path, &elsewhere).unwrap();
    fs::create_dir(&windows.path).unwrap();
    windows.change(0, |settings| settings.cursor_blinks = false, cx);
    fs::remove_dir(&windows.path).unwrap();
    fs::rename(&elsewhere, &windows.path).unwrap();

    windows.change(0, |settings| settings.palette = Palette::Vga, cx);
    let expected = Settings {
        cursor_blinks: false,
        palette: Palette::Vga,
        ..Settings::default()
    };
    windows.assert_saved_and_shown(0, &expected, cx);
    let set_aside = windows.path.with_file_name("settings.broken.toml");
    assert!(!set_aside.exists());
}

fn wait(cx: &mut TestAppContext, done: impl Fn(&mut TestAppContext) -> bool) -> bool {
    for _ in 0..1000 {
        cx.run_until_parked();
        if done(cx) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

fn listener_and_its_site() -> (TcpListener, Site) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = format!("wss://{}/bbs", listener.local_addr().unwrap());
    (listener, Site::websocket(&address).unwrap())
}

struct AfterTheFirstConnection {
    server: FakeServer,
    store: Entity<SettingsStore>,
    session: Entity<Session>,
}

impl AfterTheFirstConnection {
    fn to(site: Site, cx: &mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let server = FakeServer::start(Recording { chunks: vec![] });
        let store = cx.new(|_| {
            SettingsStore::unsaved(Settings {
                sites: vec![site.clone()],
                ..Settings::default()
            })
        });
        let destination = Destination {
            options: ConnectOptions::new(server.endpoint()),
            site,
        };
        let session = cx.new(|cx| Session::start(destination, cx));
        cx.update(|cx| next_connection_follows(&session, &store, cx));
        let can_reconnect = |cx: &mut TestAppContext| {
            session.read_with(cx, |session, _| session.status().can_reconnect())
        };
        assert!(wait(cx, can_reconnect));
        Self {
            server,
            store,
            session,
        }
    }

    fn change_site(&self, from: &Site, to: &Site, cx: &mut TestAppContext) {
        self.store.update(cx, |store, cx| {
            store.change(|settings| settings.put_site(Some(from), to.clone()), cx);
        });
        cx.run_until_parked();
    }

    fn reconnect(&self, cx: &mut TestAppContext) {
        self.session.update(cx, |session, cx| session.reconnect(cx));
    }
}

#[gpui::test]
fn a_new_address_waits_for_the_person_to_reconnect(cx: &mut TestAppContext) {
    let (second, site) = listener_and_its_site();
    let started = AfterTheFirstConnection::to(Site::ptt(), cx);
    started.change_site(&Site::ptt(), &site, cx);
    std::thread::sleep(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    assert!(second.accept().is_err());

    started.reconnect(cx);
    assert!(wait(cx, |_| second.accept().is_ok()));
    assert_eq!(started.server.connection_count(), 1);
}

#[gpui::test]
fn an_address_changed_and_changed_back_is_the_one_connected_to(cx: &mut TestAppContext) {
    let [(first, listed), (second, tried)] = [(); 2].map(|()| listener_and_its_site());
    let started = AfterTheFirstConnection::to(listed.clone(), cx);
    started.change_site(&listed, &tried, cx);
    started.change_site(&tried, &listed, cx);
    started.reconnect(cx);
    assert!(wait(cx, |_| first.accept().is_ok()));
    assert!(second.accept().is_err());
}
