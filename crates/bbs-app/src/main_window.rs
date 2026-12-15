use bbs_screen::{Color, ScreenModel};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, rgb};

use crate::{grid_element::GridElement, palette::pcman_rgb};

pub struct MainWindow {
    page: Entity<ScreenModel>,
}

impl MainWindow {
    pub fn new(page: Entity<ScreenModel>) -> Self {
        Self { page }
    }
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(pcman_rgb(Color::Black)))
            .child(GridElement::new(self.page.clone()))
    }
}
