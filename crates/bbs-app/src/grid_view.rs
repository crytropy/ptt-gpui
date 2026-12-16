use std::{borrow::Cow, ops::Range, time::Duration};

use bbs_screen::{COLUMNS, DEFAULT_BACKGROUND, Position, ROWS, ScreenModel};
use gpui::{
    App, Bounds, Context, Entity, EntityInputHandler, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, KeystrokeEvent, ParentElement, Pixels, Point, Render, Styled,
    Subscription, Task, UTF16Selection, Window, div, point, rgb, size,
};

use crate::{
    composition::Composition,
    grid_element::GridElement,
    keys::{self, CharacterKey, TextToSend},
    paint_plan::{Visible, has_blinking_text},
    palette::pcman_rgb,
};

pub const INITIAL_WIDTH: f32 = 960.0;
pub const INITIAL_HEIGHT: f32 = 720.0;
pub const BLINK_INTERVAL: Duration = Duration::from_millis(500);

type TypedListener = Box<dyn Fn(Vec<u8>, &mut App)>;

pub struct GridView {
    model: Entity<ScreenModel>,
    focus: FocusHandle,
    on_typed: Option<TypedListener>,
    text_input_is_busy: bool,
    composition: Option<Composition>,
    characters_not_sent: Vec<char>,
    cursor_blinks: bool,
    last_cursor: Position,
    blink: Blink,
    _sees_keys_before_shortcuts: Subscription,
    _follows_the_page: Subscription,
}

enum Blink {
    Idle,
    Running { is_shown: bool, _timer: Task<()> },
    Still(Visible),
}

impl GridView {
    pub fn new(model: Entity<ScreenModel>, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let mut view = Self {
            last_cursor: model.read(cx).cursor(),
            cursor_blinks: true,
            blink: Blink::Idle,
            _follows_the_page: cx.observe(&model, |this, _, cx| this.follow_page(cx)),
            model,
            focus: cx.focus_handle(),
            on_typed: None,
            text_input_is_busy: false,
            composition: None,
            characters_not_sent: Vec::new(),
            _sees_keys_before_shortcuts: cx.intercept_keystrokes(move |event, window, cx| {
                let _ = this.update(cx, |this, cx| this.take_key(event, window, cx));
            }),
        };
        view.update_blinking(cx);
        view
    }

    pub fn still(mut self, visible: Visible) -> Self {
        self.blink = Blink::Still(visible);
        self
    }

    pub fn set_cursor_blinks(&mut self, blinks: bool, cx: &mut Context<Self>) {
        self.cursor_blinks = blinks;
        self.update_blinking(cx);
        cx.notify();
    }

    pub fn visible(&self) -> Visible {
        match self.blink {
            Blink::Idle => Visible::EVERYTHING,
            Blink::Running { is_shown, .. } => Visible {
                cursor: is_shown || !self.cursor_blinks,
                blinking_text: is_shown,
            },
            Blink::Still(visible) => visible,
        }
    }

    fn follow_page(&mut self, cx: &mut Context<Self>) {
        let cursor = self.shown_page(cx).cursor();
        let has_moved = std::mem::replace(&mut self.last_cursor, cursor) != cursor;
        if has_moved && self.cursor_blinks && matches!(self.blink, Blink::Running { .. }) {
            self.blink = Blink::Idle;
        }
        self.update_blinking(cx);
        cx.notify();
    }

    fn update_blinking(&mut self, cx: &mut Context<Self>) {
        let something_blinks = self.cursor_blinks || has_blinking_text(&self.shown_page(cx));
        match self.blink {
            Blink::Idle if something_blinks => {
                self.blink = Blink::Running {
                    is_shown: true,
                    _timer: cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor().timer(BLINK_INTERVAL).await;
                            if this.update(cx, Self::blink).is_err() {
                                break;
                            }
                        }
                    }),
                };
            }
            Blink::Running { .. } if !something_blinks => self.blink = Blink::Idle,
            _ => {}
        }
    }

    fn blink(&mut self, cx: &mut Context<Self>) {
        if let Blink::Running { is_shown, .. } = &mut self.blink {
            *is_shown = !*is_shown;
            cx.notify();
        }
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
            Some(CharacterKey::Typed(text)) if !self.text_input_is_busy => {
                cx.stop_propagation();
                self.type_text(&text, cx);
            }
            Some(CharacterKey::LeftToTextInput) => self.text_input_is_busy = true,
            Some(CharacterKey::Reserved) => cx.stop_propagation(),
            Some(CharacterKey::Typed(_)) | None => {}
        }
    }

    fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let TextToSend {
            bytes,
            without_code,
        } = keys::text_to_send(text);
        self.typed(bytes, cx);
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

    fn set_composition(&mut self, composition: Option<Composition>, cx: &mut Context<Self>) {
        if self.composition.is_some() || composition.is_some() {
            self.composition = composition;
            self.follow_page(cx);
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus.is_focused(window) {
            self.composition = None;
        }
        if self.composition.is_some() {
            window.invalidate_character_coordinates();
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::take_character))
            .size_full()
            .bg(rgb(pcman_rgb(DEFAULT_BACKGROUND)))
            .child(GridElement::new(cx.entity(), self.visible()))
    }
}

impl EntityInputHandler for GridView {
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        true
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
        self.type_text(text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        self.composition.as_ref().map(Composition::range)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let caret = self.composition.as_ref().map_or(0, Composition::caret);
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
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let cursor = self.model.read(cx).cursor();
        let position = match &self.composition {
            Some(composition) => composition.position_of(range.start, cursor),
            None => cursor,
        };
        let cell = size(
            painted_grid.size.width / COLUMNS as f32,
            painted_grid.size.height / ROWS as f32,
        );
        let from_corner = point(
            cell.width * position.column as f32,
            cell.height * position.row as f32,
        );
        Some(Bounds::new(painted_grid.origin + from_corner, cell))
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
