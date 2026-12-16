//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! [`RowsView`]: the virtualized view of a [`RowSource`].

use std::sync::Arc;

use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewMarker};
use xilem::masonry::peniko::Color;
use xilem::{Pod, ViewCtx};

use super::anchor::KeyWindow;
use super::children::RowChildren;
use super::source::{RowAction, RowCommand, RowInfo, RowSource, RowView};
use super::type_select;
use crate::masonry::list::{ListWidget, ListWidgetAction};
use crate::masonry::virtual_rows::{
    RowControl, RowEvent, RowHeight, RowHost, RowKey, RowOptions, RowPress,
};
use crate::xilem::traits::SelectionModifiers;

/// Whether a key is selected, read from the app state.
pub type IsSelected<State, Key> = Arc<dyn Fn(&State, &Key) -> bool + Send + Sync>;

/// A handler of row actions.
pub type RowHandler<State, Key> = Arc<dyn Fn(&mut State, RowAction<Key>) + Send + Sync>;

/// The virtualized view of a [`RowSource`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct RowsView<Src: RowSource> {
    source: Src,
    is_selected: Option<IsSelected<Src::State, Src::Key>>,
    handler: Option<RowHandler<Src::State, Src::Key>>,
    row_height: RowHeight,
    striped: bool,
    hover_bg: Option<Color>,
    rows_take_clicks: bool,
}

/// The view state of a [`RowsView`].
pub struct RowsViewState<Src: RowSource> {
    children: RowChildren<Src::State, RowView<Src::State>>,
    snapshot: Src::Snapshot,
    len: usize,
    /// The selected key the keyboard continues from; scrolled to when it changes.
    current: Option<Src::Key>,
    /// The keys of the loaded rows, for scroll anchoring (see `anchor.rs`).
    window: KeyWindow<Src::Key>,
}

/// Rows whose keys are kept after the first build, before any row is loaded.
const FIRST_WINDOW: usize = 128;

/// The virtualized view of `source`.
pub fn rows<Src: RowSource>(source: Src) -> RowsView<Src> {
    RowsView {
        source,
        is_selected: None,
        handler: None,
        row_height: RowHeight::Fixed(28.0),
        striped: false,
        hover_bg: None,
        rows_take_clicks: false,
    }
}

impl<Src: RowSource> RowsView<Src> {
    /// Marks the rows whose keys `is_selected` accepts.
    pub fn selected(mut self, is_selected: IsSelected<Src::State, Src::Key>) -> Self {
        self.is_selected = Some(is_selected);
        self
    }

    /// Handles the row actions.
    pub fn on_action(mut self, handler: RowHandler<Src::State, Src::Key>) -> Self {
        self.handler = Some(handler);
        self
    }

    /// Fixed at 28 px unless set here.
    pub fn row_height(mut self, height: RowHeight) -> Self {
        self.row_height = height;
        self
    }

    /// The background of the row under the pointer.
    pub fn hover_bg(mut self, color: Color) -> Self {
        self.hover_bg = Some(color);
        self
    }

    /// Whether odd rows are marked as striped.
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /// Leaves clicks to the rows; only the keyboard is handled here.
    pub fn rows_take_clicks(mut self) -> Self {
        self.rows_take_clicks = true;
        self
    }

    /// What was given to [`rows`].
    pub fn source(&self) -> &Src {
        &self.source
    }

    fn is_row_selected(&self, state: &Src::State, snapshot: &Src::Snapshot, row: usize) -> bool {
        match (&self.is_selected, self.source.key(state, snapshot, row)) {
            (Some(is_selected), Some(key)) => is_selected(state, &key),
            _ => false,
        }
    }

    /// The selected row the keyboard continues from: the focused one if it is selected (the
    /// end of a shift selection, say), else the first selected one.
    fn current_row(
        &self,
        state: &Src::State,
        snapshot: &Src::Snapshot,
        focused: Option<usize>,
    ) -> Option<usize> {
        self.is_selected.as_ref()?;
        let len = self.source.len(snapshot);
        focused
            .filter(|&row| row < len && self.is_row_selected(state, snapshot, row))
            .or_else(|| (0..len).find(|&row| self.is_row_selected(state, snapshot, row)))
    }

    fn report(&self, action: RowAction<Src::Key>, app_state: &mut Src::State) -> MessageResult<()> {
        match &self.handler {
            Some(handler) => {
                handler(app_state, action);
                MessageResult::Action(())
            }
            None => MessageResult::Nop,
        }
    }

    /// The row a press selects. The keyboard steps over rows without a key (section headers)
    /// in its direction, or back if there is none.
    fn pressed_row(
        &self,
        state: &Src::State,
        snapshot: &Src::Snapshot,
        press: &RowPress,
    ) -> Option<usize> {
        let selectable = |row: &usize| self.source.key(state, snapshot, *row).is_some();
        let row = press.row_index;
        if press.click_count > 0 || selectable(&row) {
            return Some(row);
        }
        let after = || (row..self.source.len(snapshot)).find(selectable);
        let before = || (0..row).rev().find(selectable);
        if press.previous.is_some_and(|previous| previous > row) {
            before().or_else(after)
        } else {
            after().or_else(before)
        }
    }

    fn on_row_event(
        &self,
        event: RowEvent,
        snapshot: &Src::Snapshot,
        element: &mut Mut<'_, Pod<ListWidget>>,
        state: &mut Src::State,
    ) -> MessageResult<()> {
        let key_of = |state: &Src::State, row| self.source.key(state, snapshot, row);
        let action = match event {
            RowEvent::Select(press) => {
                let Some(row) = self.pressed_row(state, snapshot, &press) else {
                    return MessageResult::Nop;
                };
                if row != press.row_index {
                    element.focus_row(row);
                }
                let modifiers = SelectionModifiers {
                    shift: press.shift,
                    command: press.command,
                    alt: false,
                };
                key_of(state, row).map(|key| RowAction::Select(key, modifiers))
            }
            RowEvent::Activate(press) => key_of(state, press.row_index).map(RowAction::Activate),
            RowEvent::Key(key_action) => {
                let command = match key_action.key {
                    RowKey::Character(typed) => type_select::next_match(
                        self.source.len(snapshot),
                        key_action.row_index,
                        typed,
                        |row| self.source.label(state, snapshot, row),
                    )
                    .map(RowCommand::Focus),
                    key => key_action
                        .row_index
                        .and_then(|row| self.source.on_key(state, snapshot, row, key)),
                };
                match command {
                    Some(RowCommand::Focus(row)) => {
                        element.focus_row(row);
                        key_of(state, row)
                            .map(|key| RowAction::Select(key, SelectionModifiers::NONE))
                    }
                    Some(RowCommand::Emit(action)) => Some(action),
                    None => None,
                }
            }
        };
        match action {
            Some(action) => self.report(action, state),
            None => MessageResult::Nop,
        }
    }
}

impl<Src: RowSource> ViewMarker for RowsView<Src> {}

impl<Src: RowSource> View<Src::State, (), ViewCtx> for RowsView<Src> {
    type Element = Pod<ListWidget>;
    type ViewState = RowsViewState<Src>;

    fn build(
        &self,
        ctx: &mut ViewCtx,
        app_state: &mut Src::State,
    ) -> (Self::Element, Self::ViewState) {
        let snapshot = self.source.snapshot(app_state);
        let len = self.source.len(&snapshot);
        let mut widget = ListWidget::new(self.row_height);
        let rows = widget.rows();
        rows.state_mut().set_item_count(len);
        rows.options = RowOptions {
            hover_color: self.hover_bg,
            reported_keys: self.source.reported_keys(),
            rows_take_clicks: self.rows_take_clicks,
            ..RowOptions::default()
        };
        let current_row = self.current_row(app_state, &snapshot, None);
        if let Some(row) = current_row {
            rows.focus_row(row);
        }
        let pod = ctx.with_action_widget(|ctx| ctx.create_pod(widget));
        let current = current_row.and_then(|row| self.source.key(app_state, &snapshot, row));
        let mut window = KeyWindow::default();
        window.capture(0..len.min(FIRST_WINDOW), |row| {
            self.source.key(app_state, &snapshot, row)
        });
        let state = RowsViewState {
            children: RowChildren::default(),
            snapshot,
            len,
            current,
            window,
        };
        (pod, state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut Src::State,
    ) {
        // Scroll anchoring: where the first visible row was, before the count changes.
        let anchor = element.scroll_anchor();
        view_state.snapshot = self.source.snapshot(app_state);
        let snapshot = &view_state.snapshot;
        let len = self.source.len(snapshot);
        let placement = anchor
            .and_then(|(row, _)| {
                view_state
                    .window
                    .find(row, len, |r| self.source.key(app_state, snapshot, r))
            })
            .filter(|(old, new)| old != new)
            .map(|(old, new)| (new, element.row_y(old)));
        if len != view_state.len {
            element.set_item_count(len);
            view_state.len = len;
        }
        if let Some((row, y)) = placement {
            element.place_row(row, y);
        }
        if self.row_height != prev.row_height {
            element.set_row_height(self.row_height);
        }
        if self.hover_bg != prev.hover_bg {
            element.set_hover_color(self.hover_bg);
        }
        element.set_reported_keys(self.source.reported_keys());

        if let Some(row) = self.current_row(app_state, snapshot, element.focused_row()) {
            let key = self.source.key(app_state, snapshot, row);
            if key == view_state.current {
                // Rows above were added or removed: the selected row moved, the user did not.
                element.set_focused_row(row);
            } else {
                element.focus_row(row);
                view_state.current = key;
            }
        } else if self.is_selected.is_some() {
            view_state.current = None;
        }

        view_state
            .children
            .rebuild(ctx, &mut element, app_state, len, |state, index| {
                let info = RowInfo {
                    index,
                    selected: self.is_row_selected(state, snapshot, index),
                    striped: self.striped && index % 2 == 1,
                    section: None,
                };
                self.source.row(state, snapshot, info)
            });
        let loaded = element.loaded_rows();
        view_state
            .window
            .capture(loaded, |row| self.source.key(app_state, snapshot, row));
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        view_state.children.teardown(ctx, &mut element);
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut Src::State,
    ) -> MessageResult<()> {
        if let Some(result) = view_state
            .children
            .message(message, &mut element, app_state)
        {
            return result;
        }
        let Some(action) = message.take_message::<ListWidgetAction>() else {
            tracing::error!(?message, "Wrong message type in RowsView::message");
            return MessageResult::Stale;
        };
        match *action {
            ListWidgetAction::RangeChanged(range) => {
                view_state.children.set_pending(range);
                MessageResult::RequestRebuild
            }
            ListWidgetAction::Row(event) => {
                self.on_row_event(event, &view_state.snapshot, &mut element, app_state)
            }
        }
    }
}
