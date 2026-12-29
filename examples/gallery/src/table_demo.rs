//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Table demo - virtualized table, testing with 10,000 rows.

use masonry::layout::{AsUnit, Length};
use xilem::WidgetView;
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::views::{button, checkbox, flex_col, flex_row, label};

use xilem_extras::FlowDirection;
use xilem_extras::masonry::table::ColumnResizeMode;
use xilem_extras::xilem::table::{
    SortDirection, SortOrder, TableAction, row_cells, table, table_cell,
};
use xilem_extras::xilem::theme::Theme;
use xilem_extras::xilem::traits::{Keyed, SelectionState};

use crate::app_model::AppModel;
use crate::mock_data::{Cyclist, Language, cyclist_display_name, cyclist_display_route};

/// English/Arabic title for each column key, used by the header-language
/// toggle. Keys stay stable (data lookups depend on them); only the title
/// swaps, exercising `detect_direction`'s live auto-detection from real
/// header content. (Left to Right or Right to left)
fn column_title(key: &str, lang: Language) -> &'static str {
    match (key, lang) {
        ("name", Language::Latin) => "Name",
        ("name", Language::Arabic) => "الاسم",
        ("route", Language::Latin) => "Route",
        ("route", Language::Arabic) => "المسار",
        ("distance_km", Language::Latin) => "Distance",
        ("distance_km", Language::Arabic) => "المسافة",
        ("joy_level", Language::Latin) => "Joy",
        ("joy_level", Language::Arabic) => "البهجة",
        _ => "?",
    }
}

pub fn table_demo(model: &mut AppModel) -> impl WidgetView<AppModel> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);
    let language = model.virtual_table_header_language;
    prepare_table(model);

    let status = status_line(model, theme);
    let toolbar = toolbar(model);
    let row_count = model.virtual_cyclists.len();

    // Style knobs are chained onto the constructor as SwiftUI-style modifiers.
    //
    // `table` always wraps itself in its own internal `Portal` (needed so
    // it can compensate the scroll position when RTL's live mirror anchor
    // shifts every column on growth) — `Overflow` mode leaves both axes
    // free to scroll; `FixedViewport` mode constrains both, making it
    // behave as a plain passthrough.
    let table_view = table(
        &model.virtual_cyclists,
        &model.virtual_table_columns,
        &model.virtual_table_column_widths,
        &model.virtual_table_selection,
        &model.virtual_table_sort,
        move |state: &mut AppModel,
              idx: usize,
              is_selected: bool,
              is_striped: bool,
              widths: &[f64],
              x_offsets: &[f64],
              _direction: FlowDirection| {
            let background = if is_selected {
                theme.active_bg()
            } else if is_striped {
                theme.section_bg()
            } else {
                Color::TRANSPARENT
            };
            // Row content follows the header language directly — there's no
            // independent content toggle; an Arabic header means Arabic content.
            let texts = row_texts(&state.virtual_cyclists[idx], language);
            row_view(texts, widths, x_offsets, theme.text(), background)
        },
        on_table_action,
    )
    .resize_mode(model.virtual_table_resize_mode)
    .column_divider(model.virtual_table_column_dividers);

    flex_col((
        label("Table Demo")
            .text_size(16.0)
            .weight(xilem::style::FontWeight::BOLD)
            .color(theme.text()),
        label(format!("{row_count} rows - only visible rows are rendered"))
            .text_size(12.0)
            .color(theme.text_secondary()),
        table_view,
        status,
        toolbar,
    ))
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}

/// Brings the parts of the model the table borrows up to date.
fn prepare_table(model: &mut AppModel) {
    // Sorted ids, for shift-selection to work.
    let sorted_ids: Vec<u64> = model
        .virtual_table_sort
        .sort_indices(&model.virtual_cyclists)
        .iter()
        .map(|&idx| model.virtual_cyclists[idx].key())
        .collect();
    model.virtual_table_selection.set_items(sorted_ids);

    // Updated in place on the model-owned Vec (rather than building a new temporary one) so
    // the borrow passed to `table` lives as long as the returned view needs it to.
    let language = model.virtual_table_header_language;
    for col in model.virtual_table_columns.iter_mut() {
        col.title = column_title(&col.key, language).to_string();
    }
}

/// The cells of a row in the order of the columns.
fn row_texts(cyclist: &Cyclist, language: Language) -> [String; 4] {
    [
        cyclist_display_name(cyclist, language),
        cyclist_display_route(cyclist, language),
        format!("{:.1} km", cyclist.distance_km),
        format!("{}/10", cyclist.joy_level),
    ]
}

/// Cells are placed at their absolute x-offsets — the exact mechanism the header uses for its
/// own cells (see `row_cells`'s doc comment) — in natural data order; no reordering needed
/// since absolute placement makes order irrelevant for both LTR and RTL.
fn row_view(
    texts: [String; 4],
    widths: &[f64],
    x_offsets: &[f64],
    color: Color,
    background: Color,
) -> impl WidgetView<AppModel, (), Widget: Sized> + use<> {
    const FALLBACK_WIDTHS: [f64; 4] = [200.0, 200.0, 100.0, 60.0];
    let cells = texts
        .into_iter()
        .zip(FALLBACK_WIDTHS)
        .enumerate()
        .map(|(column, (text, fallback))| {
            let text = label(text)
                .text_size(13.0)
                .color(color)
                .padding(Length::px(4.0));
            // Use column widths from the table (supports resize).
            table_cell(text, widths.get(column).copied().unwrap_or(fallback))
        })
        .collect();
    row_cells(cells, widths, x_offsets)
        .background_color(background)
        .height(28.px())
}

fn on_table_action(model: &mut AppModel, action: TableAction<u64>) {
    match action {
        TableAction::Select(id, mods) => model.virtual_table_selection.select(id, mods),
        // Double-click: could open details
        TableAction::Activate(id) => model.last_click_mods = format!("Activated cyclist #{id}"),
        TableAction::Sort(column, direction) => {
            model.virtual_table_sort = SortOrder::single(&*column, direction);
        }
        TableAction::ColumnResized(widths) => {
            for (column_key, width) in widths {
                model.virtual_table_column_widths.set(&column_key, width);
            }
        }
    }
}

/// What the table is sorted by and how many rows are selected.
fn status_line(model: &AppModel, theme: Theme) -> impl WidgetView<AppModel> + use<> {
    let direction = match model.virtual_table_sort.direction() {
        Some(SortDirection::Ascending) => "(asc)",
        Some(SortDirection::Descending) => "(desc)",
        None => "",
    };
    let column = model.virtual_table_sort.primary_column().unwrap_or("none");
    let selected = model.virtual_table_selection.count();
    let text = move |text: String| label(text).text_size(12.0).color(theme.text_secondary());
    flex_row((
        text(format!("Sort: {column} {direction}")),
        text(format!("Selected: {selected} cyclists")),
    ))
    .gap(16.px())
}

/// The buttons that change the selection, the resize mode, the language and the dividers.
fn toolbar(model: &AppModel) -> impl WidgetView<AppModel> + use<> {
    let (resize_title, other_resize_mode) = match model.virtual_table_resize_mode {
        ColumnResizeMode::Overflow => ("Resize: Overflow", ColumnResizeMode::FixedViewport),
        ColumnResizeMode::FixedViewport => ("Resize: Fixed Viewport", ColumnResizeMode::Overflow),
    };
    let (language_title, other_language) = match model.virtual_table_header_language {
        Language::Latin => ("Header: Latin", Language::Arabic),
        Language::Arabic => ("Header: Arabic", Language::Latin),
    };
    flex_row((
        button(label("Clear Selection"), |model: &mut AppModel| {
            model.virtual_table_selection.clear();
        }),
        button(label(resize_title), move |model: &mut AppModel| {
            model.virtual_table_resize_mode = other_resize_mode;
        }),
        button(label(language_title), move |model: &mut AppModel| {
            model.virtual_table_header_language = other_language;
        }),
        checkbox(
            "Divider",
            model.virtual_table_column_dividers,
            |model: &mut AppModel, checked: bool| {
                model.virtual_table_column_dividers = checked;
            },
        ),
    ))
    .gap(8.px())
}
