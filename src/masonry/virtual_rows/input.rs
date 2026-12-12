//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Pointer and keyboard on the rows: scrolling, hover, clicks and navigation.

use xilem::masonry::core::{
    EventCtx, PointerButtonEvent, PointerEvent, PointerScrollEvent, PointerState, PointerUpdate,
    TextEvent,
    keyboard::{Key, NamedKey},
};
use xilem::masonry::kurbo::Point;

use super::events::{RowEvent, RowPress};
use super::keys::{self, RowKeyAction};
use super::rows::VirtualRows;

impl VirtualRows {
    /// Handles scrolling, the scrollbar, hover and clicks on rows.
    pub fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        event: &PointerEvent,
    ) -> Option<RowEvent> {
        match event {
            PointerEvent::Scroll(PointerScrollEvent { delta, .. }) => {
                if self.viewport.scroll(delta, ctx.scale_factor()) {
                    ctx.request_layout();
                    ctx.request_compose();
                    ctx.set_handled();
                }
            }
            PointerEvent::Down(PointerButtonEvent { state, .. }) => {
                return self.pointer_down(ctx, state);
            }
            PointerEvent::Move(PointerUpdate { current, .. }) => {
                let pos = ctx.local_position(current.position);
                if !self.scrollbar.drag(ctx, &mut self.viewport.state, pos) {
                    self.set_hovered(ctx, Some(pos));
                }
            }
            PointerEvent::Up(..) | PointerEvent::Cancel(..) => {
                if self.scrollbar.release() {
                    ctx.request_render();
                }
            }
            PointerEvent::Leave(..) => self.set_hovered(ctx, None),
            _ => {}
        }
        None
    }

    /// A press: on the scrollbar, on rows that take their clicks themselves, or on a row.
    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, state: &PointerState) -> Option<RowEvent> {
        let pos = ctx.local_position(state.position);
        if self.scrollbar_hit_test(pos) {
            self.viewport.cancel_reveal();
            self.scrollbar.press(ctx, &mut self.viewport.state, pos);
            return None;
        }
        let row = self.viewport.row_at(pos);
        if self.options.rows_take_clicks {
            self.focused_row = row.or(self.focused_row);
            // A rename field in a row keeps the focus it took.
            if !ctx.has_focus_target() {
                ctx.request_focus();
            }
            return None;
        }
        let row_index = row?;
        ctx.request_focus();
        ctx.set_handled();
        let press = RowPress {
            row_index,
            previous: self.focused_row.replace(row_index),
            click_count: u32::from(state.count.max(1)),
            shift: state.modifiers.shift(),
            command: state.modifiers.meta() || state.modifiers.ctrl(),
        };
        Some(if press.click_count >= 2 {
            RowEvent::Activate(press)
        } else {
            RowEvent::Select(press)
        })
    }

    /// Updates what is highlighted for a pointer at `pos`, or for none.
    fn set_hovered(&mut self, ctx: &mut EventCtx<'_>, pos: Option<Point>) {
        let on_scrollbar = pos.is_some_and(|pos| self.scrollbar_hit_test(pos));
        let row = pos.and_then(|pos| self.viewport.row_at(pos));
        let scrollbar_changed = self.scrollbar.set_hovered(on_scrollbar);
        if self.hover.set_row(row) || scrollbar_changed {
            ctx.request_render();
        }
    }

    /// Handles keyboard navigation; reports the keys it does not handle itself.
    pub fn on_text_event(&mut self, ctx: &mut EventCtx<'_>, event: &TextEvent) -> Option<RowEvent> {
        let TextEvent::Keyboard(key_event) = event else {
            return None;
        };
        // While a widget in a row has the focus, such as a rename field, the keys are its own.
        if key_event.state.is_up() || !ctx.is_focus_target() {
            return None;
        }
        let key = &key_event.key;
        let shift = key_event.modifiers.shift();
        let command = key_event.modifiers.meta() || key_event.modifiers.ctrl();
        let last = self.state().item_count().checked_sub(1)?;
        let current = self.focused_row;
        let press = |row_index, click_count| RowPress {
            row_index,
            previous: current,
            click_count,
            shift,
            command,
        };

        if let Some(row) = keys::navigation_target(key, current, last, self.state().page()) {
            self.focus_row(row);
            ctx.request_layout();
            ctx.set_handled();
            return Some(RowEvent::Select(press(row, 0)));
        }
        if *key == Key::Named(NamedKey::Enter) {
            ctx.set_handled();
            return current.map(|row| RowEvent::Activate(press(row, 2)));
        }
        let key = keys::container_key(key, command, self.options.reported_keys)?;
        ctx.set_handled();
        Some(RowEvent::Key(RowKeyAction {
            row_index: current,
            key,
        }))
    }
}
