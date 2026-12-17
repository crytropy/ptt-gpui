use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Sizable, WindowExt,
    alert::Alert,
    button::Button,
    input::{Input, InputEvent, InputState},
    setting::{SettingField, SettingGroup, SettingItem, SettingPage, Settings as SettingsView},
};

use crate::{
    bundled_font, font_choices,
    palette::Palette,
    settings::{FontSettings, Settings},
    settings_store::{Problem, SettingsStore},
    site::{SiteError, Site},
};

pub const SETTINGS_BUTTON: &str = "settings";
pub const ADDRESS_FIELD: &str = "address";
pub const ADDRESS_ERROR: &str = "address-error";
pub const PROBLEM: &str = "settings-problem";

const WIDTH: f32 = 720.0;
const SHORTEST: f32 = 120.0;
const TALLEST: f32 = 460.0;
const SPACE_AROUND: f32 = 200.0;
const FOLLOWS_THE_WINDOW: &str = "window";
const FONT_SIZES: [u16; 12] = [12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48];

pub fn settings_button(store: &Entity<SettingsStore>) -> Button {
    let store = store.clone();
    Button::new(SETTINGS_BUTTON)
        .small()
        .label("設定")
        .debug_selector(|| SETTINGS_BUTTON.to_owned())
        .on_click(move |_, window, cx| open(&store, window, cx))
}

pub fn open(store: &Entity<SettingsStore>, window: &mut Window, cx: &mut App) {
    let page = cx.new(|cx| SettingsPage::new(store.clone(), window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        let height =
            (f32::from(window.viewport_size().height) - SPACE_AROUND).clamp(SHORTEST, TALLEST);
        let closing = page.clone();
        dialog
            .title("設定")
            .w(px(WIDTH))
            .font_family(bundled_font::FAMILY)
            .on_ok(|_, _, _| false)
            .on_close(move |_, _, cx| closing.update(cx, |page, cx| page.use_typed_address(cx)))
            .child(div().h(px(height)).child(page.clone()))
    });
}

pub struct SettingsPage {
    store: Entity<SettingsStore>,
    font_families: Vec<String>,
    address: Entity<InputState>,
    address_error: Option<SiteError>,
    _subscriptions: [Subscription; 2],
}

impl SettingsPage {
    fn new(store: Entity<SettingsStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let site = store.read(cx).settings().site();
        let address =
            cx.new(|cx| InputState::new(window, cx).default_value(site.address().to_owned()));
        let subscriptions = [
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.subscribe(&address, |this, _, event, cx| match event {
                InputEvent::Blur | InputEvent::PressEnter { .. } => this.use_typed_address(cx),
                InputEvent::Change | InputEvent::Focus => {}
            }),
        ];
        let text_system = cx.text_system().clone();
        cx.spawn(async move |this, cx| {
            let families = cx
                .background_spawn(async move {
                    font_choices::aligned_besides_the_bundled_one(&text_system)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.font_families = families;
                cx.notify();
            });
        })
        .detach();
        Self {
            store,
            font_families: Vec::new(),
            address,
            address_error: None,
            _subscriptions: subscriptions,
        }
    }

    fn use_typed_address(&mut self, cx: &mut Context<Self>) {
        let typed = Site::websocket(&self.address.read(cx).value());
        self.address_error = typed.as_ref().err().copied();
        if let Ok(site) = typed {
            self.store.update(cx, |store, cx| {
                store.change(|settings| { let old = settings.site(); settings.put_site(Some(&old), site) }, cx);
            });
        }
        cx.notify();
    }

    fn go_back_to_ptt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.address.update(cx, |address, cx| {
            address.set_value(Site::ptt().address().to_owned(), window, cx);
        });
        self.use_typed_address(cx);
    }

    fn dropdown(
        &self,
        options: Vec<(SharedString, SharedString)>,
        value: fn(&Settings) -> SharedString,
        choose: fn(&mut Settings, &str),
    ) -> SettingField<SharedString> {
        let (shown, changed) = (self.store.clone(), self.store.clone());
        SettingField::scrollable_dropdown(
            options,
            move |cx| value(shown.read(cx).settings()),
            move |chosen, cx| {
                changed.update(cx, |store, cx| {
                    store.change(|settings| choose(settings, &chosen), cx);
                });
            },
        )
        .default_value(value(&Settings::default()))
    }

    fn appearance(&self, cx: &App) -> SettingPage {
        let font = self.store.read(cx).settings().font.clone();
        let (shown, changed) = (self.store.clone(), self.store.clone());
        let blinking = SettingField::switch(
            move |cx| shown.read(cx).settings().cursor_blinks,
            move |blinks, cx| {
                changed.update(cx, |store, cx| {
                    store.change(|settings| settings.cursor_blinks = blinks, cx);
                });
            },
        )
        .default_value(true);
        SettingPage::new("外觀")
            .group(
                SettingGroup::new()
                    .title("字")
                    .item(
                        SettingItem::new(
                            "字型",
                            self.dropdown(
                                self.font_options(&font),
                                |settings| settings.font.family.clone().into(),
                                |settings, family| settings.font.family = family.to_owned(),
                            ),
                        )
                        .description("只列出全形剛好是半形兩倍寬的字型"),
                    )
                    .item(
                        SettingItem::new(
                            "字級",
                            self.dropdown(size_options(&font), shown_size, choose_size),
                        )
                        .description("固定字級在視窗放不下時會自動縮小"),
                    ),
            )
            .group(
                SettingGroup::new()
                    .title("顏色和游標")
                    .item(SettingItem::new(
                        "色盤",
                        self.dropdown(
                            Palette::ALL
                                .map(|palette| {
                                    (palette_id(palette).into(), palette_name(palette).into())
                                })
                                .to_vec(),
                            |settings| palette_id(settings.palette).into(),
                            |settings, id| {
                                let chosen = Palette::ALL
                                    .into_iter()
                                    .find(|palette| palette_id(*palette) == id);
                                settings.palette = chosen.unwrap_or_default();
                            },
                        ),
                    ))
                    .item(SettingItem::new("游標閃爍", blinking)),
            )
    }

    fn font_options(&self, font: &FontSettings) -> Vec<(SharedString, SharedString)> {
        let mut families = vec![bundled_font::FAMILY];
        families.extend(self.font_families.iter().map(String::as_str));
        families.push(&font.family);
        let mut options: Vec<(SharedString, SharedString)> = Vec::new();
        for family in families {
            if options.iter().all(|(listed, _)| listed != family) {
                let name = if family == bundled_font::FAMILY {
                    "更紗等寬黑體 TC（內附）".into()
                } else {
                    SharedString::from(family.to_owned())
                };
                options.push((family.to_owned().into(), name));
            }
        }
        options
    }

    fn connection(&self, cx: &mut Context<Self>) -> SettingPage {
        let this = cx.entity();
        let (dirty, reset) = (this.clone(), this.clone());
        let address = SettingField::render(move |_, _, cx| {
            let page = this.read(cx);
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    Input::new(&page.address)
                        .id(ADDRESS_FIELD)
                        .aria_label("位址"),
                )
                .when_some(page.address_error, |field, error| {
                    field.child(
                        div()
                            .debug_selector(|| ADDRESS_ERROR.to_owned())
                            .child(Alert::error("address-alert", error.message()).small()),
                    )
                })
        })
        .on_reset(
            move |cx| dirty.read(cx).address.read(cx).value() != Site::ptt().address(),
            move |window, cx| reset.update(cx, |page, cx| page.go_back_to_ptt(window, cx)),
        );
        SettingPage::new("連線").group(
            SettingGroup::new().item(
                SettingItem::new("位址", address)
                    .layout(gpui::Axis::Vertical)
                    .description(
                        "WebSocket 加密連線，編碼是 Big5-UAO。按「重新連線」後才會用新的位址",
                    ),
            ),
        )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let problem = self.store.read(cx).problem();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(problem, |page, problem| {
                page.child(
                    div()
                        .debug_selector(|| PROBLEM.to_owned())
                        .child(Alert::warning("problem-alert", problem_text(problem))),
                )
            })
            .child(
                div().flex_1().min_h_0().child(
                    SettingsView::new("settings-view")
                        .searchable(false)
                        .sidebar_width(px(160.0))
                        .page(self.appearance(cx))
                        .page(self.connection(cx)),
                ),
            )
    }
}

fn problem_text(problem: Problem) -> String {
    match problem {
        Problem::Unreadable { line } => {
            let place = line.map_or(String::new(), |line| format!("（第 {line} 行）"));
            format!(
                "設定檔讀不懂{place}，現在用的是預設值。下次改設定時，原本的檔案會改名成 settings.broken.toml"
            )
        }
        Problem::NotSaved => "設定存不進檔案，關掉程式就會不見".to_owned(),
        Problem::NowhereToSave => "找不到 %APPDATA%，設定只在這次有效".to_owned(),
    }
}

fn size_options(font: &FontSettings) -> Vec<(SharedString, SharedString)> {
    let mut sizes = FONT_SIZES.to_vec();
    sizes.extend(font.size);
    sizes.sort_unstable();
    sizes.dedup();
    let fixed = sizes
        .into_iter()
        .map(|size| (size.to_string().into(), size.to_string().into()));
    std::iter::once((FOLLOWS_THE_WINDOW.into(), "跟著視窗大小".into()))
        .chain(fixed)
        .collect()
}

fn shown_size(settings: &Settings) -> SharedString {
    match settings.font.size {
        Some(size) => size.to_string().into(),
        None => FOLLOWS_THE_WINDOW.into(),
    }
}

fn choose_size(settings: &mut Settings, chosen: &str) {
    settings.font.size = chosen.parse().ok();
}

fn palette_id(palette: Palette) -> &'static str {
    match palette {
        Palette::Pcman => "pcman",
        Palette::Vga => "vga",
        Palette::Campbell => "campbell",
    }
}

fn palette_name(palette: Palette) -> &'static str {
    match palette {
        Palette::Pcman => "PCMan",
        Palette::Vga => "VGA",
        Palette::Campbell => "Campbell（Windows 終端機）",
    }
}
