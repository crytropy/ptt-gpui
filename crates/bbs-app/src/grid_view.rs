use std::{borrow::Cow, ops::Range};

use bbs_screen::{DEFAULT_BACKGROUND, ScreenModel, Selection};
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, KeystrokeEvent,
    ParentElement, Pixels, Point, Render, Styled, Subscription, UTF16Selection, Window, canvas,
    deferred, div, prelude::FluentBuilder,
};

use crate::{
    blinking::Blinking,
    composition::Composition,
    grid_element::GridElement,
    grid_placement::GridPlacement,
    keys::{self, CharacterKey, TextToSend},
    look::Look,
    mouse_selection::{CopySelection, KEY_CONTEXT, MouseSelection},
    paint_plan::{Visible, has_blinking_text},
    site::Encoding,
};

pub const INITIAL_WIDTH: f32 = 960.0;
pub const INITIAL_HEIGHT: f32 = 720.0;
pub const GRID: &str = "grid";

const ABOVE_EVERY_FIELD: usize = usize::MAX;

type TypedListener = Box<dyn Fn(Vec<u8>, &mut App)>;
type EncodingSource = Box<dyn Fn(&App) -> Encoding>;

pub struct GridView {
    model: Entity<ScreenModel>,
    focus: FocusHandle,
    on_typed: Option<TypedListener>,
    encoding: Option<EncodingSource>,
    text_input_is_busy: bool,
    composition: Option<Composition>,
    is_resetting_the_input_method: bool,
    characters_not_sent: Vec<char>,
    blinking: Blinking,
    pub(crate) mouse_selection: MouseSelection,
    look: Look,
    _sees_keys_before_shortcuts: Subscription,
    _follows_the_page: Subscription,
}

impl GridView {
    pub fn new(model: Entity<ScreenModel>, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let mut view = Self {
            blinking: Blinking::new(model.read(cx).cursor()),
            _follows_the_page: cx.observe(&model, |this, _, cx| this.follow_page(cx)),
            model,
            look: Look::default(),
            focus: cx.focus_handle(),
            on_typed: None,
            encoding: None,
            text_input_is_busy: false,
            composition: None,
            is_resetting_the_input_method: false,
            characters_not_sent: Vec::new(),
            mouse_selection: MouseSelection::default(),
            _sees_keys_before_shortcuts: cx.intercept_keystrokes(move |event, window, cx| {
                let _ = this.update(cx, |this, cx| this.take_key(event, window, cx));
            }),
        };
        view.follow_page(cx);
        view
    }

    pub fn still(mut self, visible: Visible) -> Self {
        self.blinking = Blinking::still(visible);
        self
    }

    pub fn set_cursor_blinks(&mut self, blinks: bool, cx: &mut Context<Self>) {
        self.blinking.set_cursor_blinks(blinks);
        self.follow_page(cx);
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        if self.look != look {
            self.look = look;
            cx.notify();
        }
    }

    pub fn visible(&self) -> Visible {
        self.blinking.visible()
    }

    pub fn selection(&self) -> Option<Selection> {
        self.mouse_selection.selection()
    }

    pub fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let page = self.shown_page(cx).into_owned();
        self.mouse_selection.select(selection, &page);
        cx.notify();
    }

    fn copy_selection(&mut self, _: &CopySelection, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.mouse_selection.text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    fn follow_page(&mut self, cx: &mut Context<Self>) {
        let page = self.shown_page(cx);
        let (cursor, text_blinks) = (page.cursor(), has_blinking_text(&page));
        if !self.mouse_selection.is_still_on(&page) {
            self.mouse_selection = MouseSelection::default();
        }
        self.blinking.follow(cursor, text_blinks, Self::blink, cx);
        cx.notify();
    }

    fn blink(&mut self, cx: &mut Context<Self>) {
        self.blinking.toggle();
        cx.notify();
    }

    pub fn start_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.characters_not_sent.clear();
        self.mouse_selection = MouseSelection::default();
        self.text_input_is_busy = false;
        if self.composition.is_some() {
            self.set_composition(None, cx);
            self.reset_the_input_method(window, cx);
        }
        cx.notify();
    }

    fn reset_the_input_method(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_resetting_the_input_method = true;
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |this, _, cx| {
                this.is_resetting_the_input_method = false;
                cx.notify();
            });
        });
    }

    pub fn encoding_from(mut self, source: impl Fn(&App) -> Encoding + 'static) -> Self {
        self.encoding = Some(Box::new(source));
        self
    }

    fn encoding(&self, cx: &App) -> Encoding {
        self.encoding
            .as_ref()
            .map(|source| source(cx))
            .unwrap_or_default()
    }

    pub fn on_typed(mut self, listener: impl Fn(Vec<u8>, &mut App) + 'static) -> Self {
        self.on_typed = Some(Box::new(listener));
        self
    }

    pub fn shown_page<'a>(&'a self, cx: &'a App) -> Cow<'a, ScreenModel> {
        let page = self.model.read(cx);
        match &self.composition {
            Some(composition) => Cow::Owned(composition.shown_on(page)),
            None => Cow::Borrowed(page),
        }
    }

    fn take_key(&mut self, event: &KeystrokeEvent, window: &Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        if let Some(bytes) = keys::bytes_for_key(&event.keystroke) {
            cx.stop_propagation();
            if self.composition.is_none() {
                self.send(TextToSend::all(bytes), cx);
            }
        }
    }

    fn take_character(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match keys::character_key(event) {
            Some(CharacterKey::Typed(_)) if self.composition.is_some() => cx.stop_propagation(),
            Some(CharacterKey::Typed(text)) if !self.text_input_is_busy => {
                cx.stop_propagation();
                let encoding = self.encoding(cx);
                self.send(keys::text_to_send(&text, encoding), cx);
            }
            Some(CharacterKey::LeftToTextInput) => self.text_input_is_busy = true,
            Some(CharacterKey::Reserved) => cx.stop_propagation(),
            Some(CharacterKey::Typed(_)) | None => {}
        }
    }

    fn send(&mut self, text: TextToSend, cx: &mut Context<Self>) {
        let TextToSend {
            bytes,
            without_code,
        } = text;
        if let Some(listener) = &self.on_typed
            && !bytes.is_empty()
        {
            listener(bytes, cx);
        }
        if self.characters_not_sent != without_code {
            self.characters_not_sent = without_code;
            cx.notify();
        }
    }

    pub fn not_sent_notice(&self) -> Option<String> {
        (!self.characters_not_sent.is_empty()).then(|| {
            let characters: String = self.characters_not_sent.iter().collect();
            format!("Big5-UAO 沒有這些字，沒有送出：{characters}")
        })
    }

    pub fn is_composing(&self) -> bool {
        self.composition.is_some()
    }

    fn set_composition(&mut self, composition: Option<Composition>, cx: &mut Context<Self>) {
        if self.composition.is_some() || composition.is_some() {
            self.composition = composition;
            self.follow_page(cx);
        }
    }
}

impl Focusable for GridView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for GridView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.composition.is_some() && !self.focus.is_focused(window) {
            self.reset_the_input_method(window, cx);
            cx.defer_in(window, |this, _, cx| this.set_composition(None, cx));
        }
        if self.composition.is_some() {
            window.invalidate_character_coordinates();
        }
        div()
            .track_focus(&self.focus)
            .key_context(KEY_CONTEXT)
            .debug_selector(|| GRID.to_owned())
            .on_action(cx.listener(Self::copy_selection))
            .on_key_down(cx.listener(Self::take_character))
            .size_full()
            .bg(self.look.hsla(DEFAULT_BACKGROUND))
            .child(GridElement::new(cx.entity(), self.visible()))
            .when(self.is_resetting_the_input_method, |grid| {
                grid.child(keep_text_input_from_any_other_field(cx.entity()))
            })
    }
}

fn keep_text_input_from_any_other_field(grid: Entity<GridView>) -> impl IntoElement {
    deferred(canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            if let Some(focused) = window.focused(cx) {
                window.handle_input(&focused, ElementInputHandler::new(bounds, grid), cx);
            }
        },
    ))
    .with_priority(ABOVE_EVERY_FIELD)
}

impl EntityInputHandler for GridView {
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        !self.is_resetting_the_input_method
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text_input_is_busy = false;
        self.set_composition(None, cx);
        if !self.is_resetting_the_input_method {
            let encoding = self.encoding(cx);
            self.send(keys::text_to_send(text, encoding), cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_resetting_the_input_method {
            return;
        }
        let caret = new_selected_range.map(|range| range.end);
        self.set_composition(Composition::new(new_text, caret), cx);
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.set_composition(None, cx);
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.composition.as_ref().map(Composition::utf16_range)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let caret = self
            .composition
            .as_ref()
            .map_or(0, Composition::utf16_caret);
        Some(UTF16Selection {
            range: caret..caret,
            reversed: false,
        })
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
        range: Range<usize>,
        painted_grid: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cursor = self.model.read(cx).cursor();
        let position = match &self.composition {
            Some(composition) => composition.position_of(range.start, cursor),
            None => cursor,
        };
        let placement = GridPlacement::within(painted_grid, window.scale_factor());
        Some(placement.cell_bounds(position))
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
