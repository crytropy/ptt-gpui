use bbs_screen::{DEFAULT_BACKGROUND, ScreenModel};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, rgb};

use crate::{grid_element::GridElement, palette::pcman_rgb};

pub const INITIAL_WIDTH: f32 = 960.0;
pub const INITIAL_HEIGHT: f32 = 720.0;

pub struct MainWindow {
    model: Entity<ScreenModel>,
}

impl MainWindow {
    pub fn new(model: Entity<ScreenModel>) -> Self {
        Self { model }
    }
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(pcman_rgb(DEFAULT_BACKGROUND)))
            .child(GridElement::new(self.model.clone()))
    }
}
