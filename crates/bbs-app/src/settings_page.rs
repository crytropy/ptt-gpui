use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, TextSystem, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Sizable, WindowExt,
    alert::Alert,
    button::Button,
    setting::{
        SelectIndex, SettingField, SettingGroup, SettingItem, SettingPage, Settings as SettingsView,
    },
    status_bar::StatusBar,
};

use crate::{
    bundled_font, font_choices,
    palette::Palette,
    passwords::Passwords,
    settings::{FontSettings, Settings},
    settings_store::{BROKEN_FILE, Problem, SettingsStore},
    site_list::{ConnectTo, SiteList},
};

pub const SETTINGS_BUTTON: &str = "settings";
pub const SITES_BUTTON: &str = "sites";
pub const PROBLEM: &str = "settings-problem";

const WIDTH: f32 = 720.0;
const SHORTEST: f32 = 120.0;
const TALLEST: f32 = 460.0;
const SPACE_AROUND: f32 = 200.0;
const FOLLOWS_THE_WINDOW: &str = "window";
const FONT_SIZES: [u16; 12] = [12, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 48];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstShown {
    Appearance,
    Sites,
}

#[derive(Clone)]
pub struct SettingsAccess {
    pub store: Entity<SettingsStore>,
    pub passwords: Entity<Passwords>,
    pub connect_to: Option<ConnectTo>,
}

impl SettingsAccess {
    pub(crate) fn add_buttons_to(&self, bar: StatusBar) -> StatusBar {
        bar.right(self.button(SITES_BUTTON, "站台", FirstShown::Sites))
            .right(self.button(SETTINGS_BUTTON, "設定", FirstShown::Appearance))
    }

    fn button(&self, id: &'static str, label: &'static str, first_shown: FirstShown) -> Button {
        let access = self.clone();
        Button::new(id)
            .small()
            .label(label)
            .debug_selector(|| id.to_owned())
            .on_click(move |_, window, cx| access.open(first_shown, window, cx))
    }

    pub fn open(&self, first_shown: FirstShown, window: &mut Window, cx: &mut App) {
        let page = cx.new(|cx| SettingsPage::new(self, first_shown, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let height =
                (f32::from(window.viewport_size().height) - SPACE_AROUND).clamp(SHORTEST, TALLEST);
            dialog
                .title("設定")
                .w(px(WIDTH))
                .font_family(bundled_font::FAMILY)
                .on_ok(|_, _, _| false)
                .child(div().h(px(height)).child(page.clone()))
        });
    }
}

struct SettingsPage {
    store: Entity<SettingsStore>,
    font_families: Vec<String>,
    sites: Entity<SiteList>,
    first_shown: FirstShown,
    _follows_the_settings: Subscription,
}

impl SettingsPage {
    fn new(access: &SettingsAccess, first_shown: FirstShown, cx: &mut Context<Self>) -> Self {
        let SettingsAccess {
            store,
            passwords,
            connect_to,
        } = access.clone();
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
            sites: cx.new(|cx| SiteList::new(store.clone(), passwords, connect_to, cx)),
            _follows_the_settings: cx.observe(&store, |_, _, cx| cx.notify()),
            store,
            font_families: Vec::new(),
            first_shown,
        }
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
                                self.font_options(&font, cx.text_system()),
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
                                    (palette_name(palette).into(), palette_name(palette).into())
                                })
                                .to_vec(),
                            |settings| palette_name(settings.palette).into(),
                            |settings, name| {
                                let chosen = Palette::ALL
                                    .into_iter()
                                    .find(|palette| palette_name(*palette) == name);
                                settings.palette = chosen.unwrap_or_default();
                            },
                        ),
                    ))
                    .item(SettingItem::new("游標閃爍", blinking)),
            )
    }

    fn font_options(
        &self,
        font: &FontSettings,
        text_system: &TextSystem,
    ) -> Vec<(SharedString, SharedString)> {
        let mut families = vec![bundled_font::FAMILY];
        families.extend(self.font_families.iter().map(String::as_str));
        families.push(&font.family);
        let mut options: Vec<(SharedString, SharedString)> = Vec::new();
        for family in families {
            if options.iter().all(|(listed, _)| listed != family) {
                let name = if family == bundled_font::FAMILY {
                    "更紗等寬黑體 TC（內附）".into()
                } else if !font_choices::is_installed(family, text_system) {
                    format!("{family}（沒有安裝，現在用內附的）").into()
                } else {
                    SharedString::from(family.to_owned())
                };
                options.push((family.to_owned().into(), name));
            }
        }
        options
    }

    fn connection(&self) -> SettingPage {
        let sites = self.sites.clone();
        SettingPage::new("連線").group(
            SettingGroup::new()
                .title("站台")
                .item(SettingItem::render(move |_, _, _| sites.clone())),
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
                        .default_selected_index(SelectIndex {
                            page_ix: self.first_shown as usize,
                            group_ix: None,
                        })
                        .page(self.appearance(cx))
                        .page(self.connection()),
                ),
            )
    }
}

fn problem_text(problem: Problem) -> String {
    match problem {
        Problem::Unreadable { line } => {
            let place = line.map_or(String::new(), |line| format!("（第 {line} 行）"));
            format!(
                "設定檔讀不懂{place}，現在用的是預設值。下次改設定時，原本的檔案會改名成 {BROKEN_FILE}"
            )
        }
        Problem::UnusableSites { first_line, count } => format!(
            "設定檔裡有 {count} 筆站台不能用（第一筆在第 {first_line} 行），所以沒有列在清單裡。它們會照原樣留在設定檔，要改就自己改檔案"
        ),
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

fn palette_name(palette: Palette) -> &'static str {
    match palette {
        Palette::Pcman => "PCMan",
        Palette::Vga => "VGA",
        Palette::Campbell => "Campbell（Windows 終端機）",
    }
}
