use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, KeyBinding, NoAction,
    ParentElement, Render, Styled, Window, div, prelude::FluentBuilder, px,
};
use gpui_kit::component::{
    Sizable, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    dialog::DialogFooter,
};

use crate::{
    bundled_font, passwords::Passwords, settings_store::SettingsStore, site::Site,
    site_changes::remove_site,
};

pub const REMOVE_BUTTON: &str = "remove-site";
pub const KEEP_BUTTON: &str = "keep-site";
pub const REMOVAL_ERROR: &str = "site-removal-error";
pub(crate) const KEY_CONTEXT: &str = "SiteDialog";
const WIDTH: f32 = 480.0;

pub(crate) fn let_enter_press_the_focused_button(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("enter", NoAction, Some(KEY_CONTEXT))]);
}

struct Removal {
    site: Site,
    store: Entity<SettingsStore>,
    passwords: Entity<Passwords>,
    has_failed: bool,
}

pub fn ask(
    site: Site,
    store: &Entity<SettingsStore>,
    passwords: &Entity<Passwords>,
    window: &mut Window,
    cx: &mut App,
) {
    let_enter_press_the_focused_button(cx);
    let removal = cx.new(|_| Removal {
        site,
        store: store.clone(),
        passwords: passwords.clone(),
        has_failed: false,
    });
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let removing = removal.clone();
        dialog
            .title("刪除這個站台？")
            .width(px(WIDTH))
            .on_ok(|_, _, _| false)
            .child(removal.clone())
            .footer(
                div().key_context(KEY_CONTEXT).child(
                    DialogFooter::new()
                        .child(
                            Button::new(KEEP_BUTTON)
                                .label("取消")
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(Button::new(REMOVE_BUTTON).danger().label("刪除").on_click(
                            move |_, window, cx| {
                                removing.update(cx, |removal, cx| removal.remove(window, cx));
                            },
                        )),
                ),
            )
    });
}

impl Removal {
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.has_failed = remove_site(&self.site, &self.store, &self.passwords, cx).is_err();
        if !self.has_failed {
            window.close_dialog(cx);
        }
        cx.notify();
    }
}

impl Render for Removal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_the_last_one = self.store.read(cx).settings().listed_sites().len() == 1;
        div()
            .font_family(bundled_font::FAMILY)
            .flex()
            .flex_col()
            .gap_2()
            .child(self.site.address().to_owned())
            .child("存起來的密碼也會一起刪掉。")
            .when(is_the_last_one, |text| {
                text.child("這是最後一個站台，刪掉後清單會放回預設的 PTT。")
            })
            .when(self.has_failed, |text| {
                text.child(
                    div().debug_selector(|| REMOVAL_ERROR.to_owned()).child(
                        Alert::error(
                            "site-removal-alert",
                            "Windows 認證管理員刪不掉存的密碼，所以站台也沒有刪。再按一次刪除，或先到 Windows 的「認證管理員」→「Windows 認證」刪掉結尾是 .ptt-gpui 的那一筆",
                        )
                        .small(),
                    ),
                )
            })
    }
}
