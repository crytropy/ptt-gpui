use std::ops::Range;

use bbs_screen::{DEFAULT_BACKGROUND, ScreenModel};
use gpui::{
    App, Bounds, Context, Entity, EntityInputHandler, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, KeystrokeEvent, ParentElement, Pixels, Point, Render, Styled,
    Subscription, UTF16Selection, Window, div, rgb,
};

use crate::{
    grid_element::GridElement,
    keys::{self, CharacterKey},
    palette::pcman_rgb,
};

pub const INITIAL_WIDTH: f32 = 960.0;
pub const INITIAL_HEIGHT: f32 = 720.0;

type TypedListener = Box<dyn Fn(Vec<u8>, &mut App)>;

pub struct GridView {
    model: Entity<ScreenModel>,
    focus: FocusHandle,
    on_typed: Option<TypedListener>,
    text_input_is_busy: bool,
    _sees_keys_before_shortcuts: Subscription,
}

impl GridView {
    pub fn new(model: Entity<ScreenModel>, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        Self {
            model,
            focus: cx.focus_handle(),
            on_typed: None,
            text_input_is_busy: false,
            _sees_keys_before_shortcuts: cx.intercept_keystrokes(move |event, window, cx| {
                let _ = this.update(cx, |this, cx| this.take_key(event, window, cx));
            }),
        }
    }

    pub fn on_typed(mut self, listener: impl Fn(Vec<u8>, &mut App) + 'static) -> Self {
        self.on_typed = Some(Box::new(listener));
        self
    }

    fn take_key(&self, event: &KeystrokeEvent, window: &Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        if let Some(bytes) = keys::bytes_for_key(&event.keystroke) {
            cx.stop_propagation();
            self.typed(bytes, cx);
        }
    }

    fn take_character(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match keys::character_key(event) {
            Some(CharacterKey::Typed(bytes)) if !self.text_input_is_busy => {
                cx.stop_propagation();
                self.typed(bytes, cx);
            }
            Some(CharacterKey::LeftToTextInput) => self.text_input_is_busy = true,
            Some(CharacterKey::Reserved) => cx.stop_propagation(),
            Some(CharacterKey::Typed(_)) | None => {}
        }
    }

    fn typed(&self, bytes: Vec<u8>, cx: &mut App) {
        if let Some(listener) = &self.on_typed
            && !bytes.is_empty()
        {
            listener(bytes, cx);
        }
    }
}

impl Focusable for GridView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for GridView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::take_character))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(pcman_rgb(DEFAULT_BACKGROUND)))
            .child(GridElement::new(self.model.clone(), cx.entity()))
    }
}

impl EntityInputHandler for GridView {
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        false
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text_input_is_busy = false;
        self.typed(keys::bytes_for_text(text), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        _new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        None
    }

    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn bounds_for_range(
        &mut self,
        _range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
