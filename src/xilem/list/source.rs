//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! The list's row source and its builder.

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use xilem::WidgetView;
use xilem::masonry::layout::Length;
use xilem::masonry::peniko::Color;
use xilem::style::FontWeight;
use xilem::style::Style as _;
use xilem::views::label;

use crate::masonry::virtual_rows::{ReportedKeys, RowHeight};
use crate::xilem::theme::Theme;
use crate::xilem::traits::{Keyed, SelectionState};
use crate::xilem_masonry::rows::{
    IsSelected, RowAction, RowHandler, RowInfo, RowSource, RowView, RowsView, rows,
};

type ItemsFn<State, R> = dyn for<'s> Fn(&'s State) -> &'s [R] + Send + Sync;
type RowFn<State, R> = dyn Fn(&R, RowInfo) -> RowView<State> + Send + Sync;
type LabelFn<R> = dyn Fn(&R) -> String + Send + Sync;
type HeaderFn<State> = dyn Fn(&str) -> RowView<State> + Send + Sync;

/// A titled range of the list's items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListSection {
    /// The title, shown in the section's header row.
    pub title: String,
    /// The items of the section.
    pub items: Range<usize>,
}

impl ListSection {
    /// A section over `items`.
    pub fn new(title: impl Into<String>, items: Range<usize>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }
}

/// Row height and striping of a list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListStyle {
    /// The height of every row, headers included.
    pub row_height: f64,
    /// Whether odd items are marked as striped (see [`RowInfo::striped`]).
    pub striped: bool,
}

impl Default for ListStyle {
    fn default() -> Self {
        Self {
            row_height: 28.0,
            striped: false,
        }
    }
}

/// A row of a sectioned list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Header(usize),
    /// An item, its position in its section (for striping) and its section.
    Item(usize, usize, Option<usize>),
}

/// The rows of a list.
pub struct ListSource<State, R> {
    items: Arc<ItemsFn<State, R>>,
    row: Arc<RowFn<State, R>>,
    label: Option<Arc<LabelFn<R>>>,
    sections: Option<(Vec<ListSection>, Arc<HeaderFn<State>>)>,
    striped: bool,
}

/// The list's snapshot: the number of items, and for a sectioned list its rows.
pub struct ListSnapshot {
    len: usize,
    entries: Option<Vec<Entry>>,
}

impl<State, R> ListSource<State, R> {
    fn entry(&self, snapshot: &ListSnapshot, row: usize) -> Entry {
        match &snapshot.entries {
            Some(entries) => entries[row],
            None => Entry::Item(row, row, None),
        }
    }
}

impl<State, R> RowSource for ListSource<State, R>
where
    State: 'static,
    R: Keyed + 'static,
    R::Key: Clone + Sync,
{
    type State = State;
    type Key = R::Key;
    type Snapshot = ListSnapshot;

    fn snapshot(&self, state: &State) -> ListSnapshot {
        let len = (self.items)(state).len();
        let entries = self.sections.as_ref().map(|(sections, _)| {
            let mut entries = Vec::with_capacity(len + sections.len());
            for (index, section) in sections.iter().enumerate() {
                entries.push(Entry::Header(index));
                let items = section.items.start.min(len)..section.items.end.min(len);
                entries.extend(
                    items
                        .enumerate()
                        .map(|(pos, item)| Entry::Item(item, pos, Some(index))),
                );
            }
            entries
        });
        ListSnapshot { len, entries }
    }

    fn len(&self, snapshot: &ListSnapshot) -> usize {
        snapshot.entries.as_ref().map_or(snapshot.len, Vec::len)
    }

    fn key(&self, state: &State, snapshot: &ListSnapshot, row: usize) -> Option<R::Key> {
        match self.entry(snapshot, row) {
            Entry::Item(item, ..) => (self.items)(state).get(item).map(Keyed::key),
            Entry::Header(_) => None,
        }
    }

    fn label<'s>(
        &'s self,
        state: &'s State,
        snapshot: &'s ListSnapshot,
        row: usize,
    ) -> Option<Cow<'s, str>> {
        let label = self.label.as_ref()?;
        match self.entry(snapshot, row) {
            Entry::Item(item, ..) => (self.items)(state)
                .get(item)
                .map(|item| Cow::Owned(label(item))),
            Entry::Header(_) => None,
        }
    }

    fn reported_keys(&self) -> ReportedKeys {
        ReportedKeys {
            typed: self.label.is_some(),
            tree: false,
        }
    }

    fn row(&self, state: &State, snapshot: &ListSnapshot, info: RowInfo) -> RowView<State> {
        match self.entry(snapshot, info.index) {
            Entry::Header(section) => match &self.sections {
                Some((sections, header)) => header(&sections[section].title),
                None => unreachable!("headers exist only in sectioned lists"),
            },
            Entry::Item(item, position, section) => {
                let info = RowInfo {
                    striped: self.striped && position % 2 == 1,
                    section,
                    ..info
                };
                match (self.items)(state).get(item) {
                    Some(item) => (self.row)(item, info),
                    None => label("").boxed(),
                }
            }
        }
    }
}

/// The builder of a list; see [`list`].
#[must_use = "a list does nothing until .build() is called"]
pub struct List<State, R: Keyed> {
    source: ListSource<State, R>,
    style: ListStyle,
    hover_bg: Option<Color>,
    is_selected: Option<IsSelected<State, R::Key>>,
    handler: Option<RowHandler<State, R::Key>>,
}

/// A list over the slice `items` projects out of the app state.
///
/// Each row shows a label with the item's index until [`List::row`] says what it shows.
pub fn list<State, R>(
    items: impl for<'s> Fn(&'s State) -> &'s [R] + Send + Sync + 'static,
) -> List<State, R>
where
    State: 'static,
    R: Keyed + 'static,
{
    List {
        source: ListSource {
            items: Arc::new(items),
            row: Arc::new(|_item: &R, info: RowInfo| label(info.index.to_string()).boxed()),
            label: None,
            sections: None,
            striped: false,
        },
        style: ListStyle::default(),
        hover_bg: None,
        is_selected: None,
        handler: None,
    }
}

impl<State, R> List<State, R>
where
    State: 'static,
    R: Keyed + 'static,
    R::Key: Clone + Sync,
{
    /// The view of an item's row.
    pub fn row<V: WidgetView<State, ()>>(
        mut self,
        row: impl Fn(&R, RowInfo) -> V + Send + Sync + 'static,
    ) -> Self {
        self.source.row = Arc::new(move |item, info| row(item, info).boxed());
        self
    }

    /// The label type-to-jump matches: a typed letter selects the next item whose label
    /// starts with it. Without a label, typing does nothing.
    pub fn label_for(mut self, label: impl Fn(&R) -> String + Send + Sync + 'static) -> Self {
        self.source.label = Some(Arc::new(label));
        self
    }

    /// Groups the items in sections, each with a header row.
    pub fn sections(mut self, sections: Vec<ListSection>) -> Self {
        let header = self.source.sections.take().map_or_else(
            || Arc::new(default_header::<State>) as Arc<HeaderFn<State>>,
            |(_, h)| h,
        );
        self.source.sections = Some((sections, header));
        self
    }

    /// The view of a section header (with [`sections`](Self::sections)).
    pub fn section_header<V: WidgetView<State, ()>>(
        mut self,
        header: impl Fn(&str) -> V + Send + Sync + 'static,
    ) -> Self {
        let sections = self
            .source
            .sections
            .take()
            .map_or_else(Vec::new, |(sections, _)| sections);
        self.source.sections = Some((sections, Arc::new(move |title| header(title).boxed())));
        self
    }

    /// Row height and striping.
    pub fn style(mut self, style: ListStyle) -> Self {
        self.style = style;
        self.source.striped = style.striped;
        self
    }

    /// The background of the row under the pointer.
    pub fn hover_bg(mut self, color: Color) -> Self {
        self.hover_bg = Some(color);
        self
    }

    /// The selection, projected out of the app state; rows get [`RowInfo::selected`].
    pub fn selection<Sel: SelectionState<R::Key> + 'static>(
        mut self,
        selection: impl for<'s> Fn(&'s State) -> &'s Sel + Send + Sync + 'static,
    ) -> Self
    where
        R::Key: Eq + std::hash::Hash,
    {
        self.is_selected = Some(Arc::new(move |state, key| {
            selection(state).is_selected(key)
        }));
        self
    }

    /// Handles selection and activation.
    pub fn on_action(
        mut self,
        handler: impl Fn(&mut State, RowAction<R::Key>) + Send + Sync + 'static,
    ) -> Self {
        self.handler = Some(Arc::new(handler));
        self
    }

    /// The list view.
    pub fn build(self) -> RowsView<ListSource<State, R>> {
        let mut view = rows(self.source)
            .row_height(RowHeight::Fixed(self.style.row_height))
            .striped(self.style.striped);
        if let Some(hover_bg) = self.hover_bg {
            view = view.hover_bg(hover_bg);
        }
        if let Some(is_selected) = self.is_selected {
            view = view.selected(is_selected);
        }
        if let Some(handler) = self.handler {
            view = view.on_action(handler);
        }
        view
    }
}

/// The default section header: the title in bold on the section background of the dark
/// theme, as the other defaults of this crate. [`List::section_header`] replaces it.
fn default_header<State: 'static>(title: &str) -> RowView<State> {
    label(title.to_string())
        .text_size(12.0)
        .weight(FontWeight::BOLD)
        .color(Theme::Dark.text_secondary())
        .padding(Length::px(8.0))
        .background_color(Theme::Dark.section_bg())
        .boxed()
}
