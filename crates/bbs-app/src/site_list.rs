use std::rc::Rc;

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, div,
    prelude::FluentBuilder,
};
use gpui_kit::component::{
    ActiveTheme, Sizable,
    button::{Button, ButtonVariants},
};

use crate::{
    passwords::Passwords, settings_store::SettingsStore, site::Site, site_form, site_removal,
};

pub const ADD_BUTTON: &str = "add-site";

pub type ConnectTo = Rc<dyn Fn(Site, &mut Window, &mut App)>;

pub struct SiteList {
    store: Entity<SettingsStore>,
    passwords: Entity<Passwords>,
    connect_to: Option<ConnectTo>,
    _subscriptions: [Subscription; 2],
}

impl SiteList {
    pub fn new(
        store: Entity<SettingsStore>,
        passwords: Entity<Passwords>,
        connect_to: Option<ConnectTo>,
        cx: &mut Context<Self>,
    ) -> Self {
        passwords.read(cx).look_again();
        Self {
            _subscriptions: [
                cx.observe(&store, |_, _, cx| cx.notify()),
                cx.observe(&passwords, |_, _, cx| cx.notify()),
            ],
            store,
            passwords,
            connect_to,
        }
    }

    fn row(&self, index: usize, site: &Site, cx: &App) -> impl IntoElement + use<> {
        let mut facts = format!("{}・{}", site.connection().name(), site.encoding().name());
        if self.passwords.read(cx).is_saved(site) {
            facts.push_str("・存了密碼");
        }
        if index == 0 {
            facts.push_str("・下次打開連這個");
        }
        let button = |what: &'static str| {
            Button::new((what, index))
                .small()
                .label(what)
                .accessibility_label(format!("{what} {}", site.address()))
        };
        let (store, passwords) = (self.store.clone(), self.passwords.clone());
        let (edited, removed, chosen) = (site.clone(), site.clone(), site.clone());
        div()
            .flex()
            .items_center()
            .gap_2()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(site.address().to_owned()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(facts),
                    ),
            )
            .when_some(self.connect_to.clone(), |row, connect_to| {
                row.child(
                    button("連線")
                        .primary()
                        .on_click(move |_, window, cx| connect_to(chosen.clone(), window, cx)),
                )
            })
            .child(button("編輯").on_click({
                let (store, passwords) = (store.clone(), passwords.clone());
                move |_, window, cx| {
                    site_form::open(Some(edited.clone()), &store, &passwords, window, cx);
                }
            }))
            .child(button("刪除").on_click(move |_, window, cx| {
                site_removal::ask(removed.clone(), &store, &passwords, window, cx);
            }))
    }
}

impl Render for SiteList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sites = self.store.read(cx).settings().listed_sites();
        let (store, passwords) = (self.store.clone(), self.passwords.clone());
        let rows = sites.iter().enumerate();
        div()
            .w_full()
            .flex()
            .flex_col()
            .children(
                rows.map(|(index, site)| self.row(index, site, cx))
                    .collect::<Vec<_>>(),
            )
            .child(
                div().pt_3().flex().child(
                    Button::new(ADD_BUTTON).small().label("新增站台").on_click(
                        move |_, window, cx| {
                            site_form::open(None, &store, &passwords, window, cx);
                        },
                    ),
                ),
            )
    }
}
