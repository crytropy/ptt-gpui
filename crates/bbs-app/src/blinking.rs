use std::time::Duration;

use bbs_screen::Position;
use gpui::{Context, Task};

use crate::paint_plan::Visible;

pub const BLINK_INTERVAL: Duration = Duration::from_millis(500);

pub struct Blinking {
    cursor_blinks: bool,
    last_cursor: Position,
    phase: Phase,
}

enum Phase {
    Idle,
    Running { is_shown: bool, _timer: Task<()> },
    Still(Visible),
}

impl Blinking {
    pub fn new(cursor: Position) -> Self {
        Self {
            cursor_blinks: true,
            last_cursor: cursor,
            phase: Phase::Idle,
        }
    }

    pub fn still(visible: Visible) -> Self {
        Self {
            phase: Phase::Still(visible),
            ..Self::new(Position::default())
        }
    }

    pub fn set_cursor_blinks(&mut self, blinks: bool) {
        self.cursor_blinks = blinks;
    }

    pub fn visible(&self) -> Visible {
        match self.phase {
            Phase::Idle => Visible::EVERYTHING,
            Phase::Running { is_shown, .. } => Visible {
                cursor: is_shown || !self.cursor_blinks,
                blinking_text: is_shown,
            },
            Phase::Still(visible) => visible,
        }
    }

    pub fn follow<V: 'static>(
        &mut self,
        cursor: Position,
        text_blinks: bool,
        toggle: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        let has_moved = std::mem::replace(&mut self.last_cursor, cursor) != cursor;
        if has_moved && self.cursor_blinks && matches!(self.phase, Phase::Running { .. }) {
            self.phase = Phase::Idle;
        }
        let something_blinks = self.cursor_blinks || text_blinks;
        match self.phase {
            Phase::Idle if something_blinks => {
                self.phase = Phase::Running {
                    is_shown: true,
                    _timer: cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor().timer(BLINK_INTERVAL).await;
                            if this.update(cx, toggle).is_err() {
                                break;
                            }
                        }
                    }),
                };
            }
            Phase::Running { .. } if !something_blinks => self.phase = Phase::Idle,
            _ => {}
        }
    }

    pub fn toggle(&mut self) {
        if let Phase::Running { is_shown, .. } = &mut self.phase {
            *is_shown = !*is_shown;
        }
    }
}
