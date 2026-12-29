//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Sectioned list demo - demonstrates grouped lists with section headers.

use masonry::layout::{AsUnit, Length};
use xilem::WidgetView;
use xilem::masonry::peniko::Color;
use xilem::style::FontWeight;
use xilem::style::Style;
use xilem::views::{CrossAxisAlignment, FlexExt, button, flex_col, flex_row, label};

use xilem_extras::xilem::list::{ListSection, ListStyle, RowAction, list};
use xilem_extras::xilem::theme::Theme;
use xilem_extras::xilem::traits::SelectionState;
use xilem_material_icons::{FONT_FAMILY, ICON_SIZE_SM, icons};

use crate::app_model::AppModel;

const ICON_STAR: Color = Color::from_rgb8(255, 200, 50);
const ICON_RECENT: Color = Color::from_rgb8(100, 150, 255);
const ICON_CONTACT: Color = Color::from_rgb8(100, 180, 100);

fn section_header(title: &str, theme: Theme) -> impl WidgetView<AppModel, ()> + use<> {
    flex_row((label(title.to_string())
        .text_size(12.0)
        .weight(FontWeight::BOLD)
        .color(theme.text_secondary()),))
    .padding(Length::px(8.0))
    .background_color(theme.page_bg())
}

fn contact_item(
    name: String,
    email: String,
    icon: &str,
    icon_color: Color,
    is_selected: bool,
    is_striped: bool,
    theme: Theme,
) -> impl WidgetView<AppModel, ()> {
    let row_bg = if is_selected {
        theme.active_bg()
    } else if is_striped {
        theme.section_bg()
    } else {
        Color::TRANSPARENT
    };

    flex_row((
        label(icon.to_string())
            .font(FONT_FAMILY)
            .text_size(ICON_SIZE_SM)
            .color(icon_color)
            .width(24.px()),
        flex_col((
            label(name).text_size(13.0).color(theme.text()),
            label(email).text_size(11.0).color(theme.text_secondary()),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(2.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(8.px())
    .padding(Length::px(8.0))
    .background_color(row_bg)
}

pub fn sectioned_list_demo(model: &mut AppModel) -> impl WidgetView<AppModel, ()> + use<'_> {
    let theme = Theme::from_dark(model.dark_mode);

    // Create sections from contacts
    // For demo: first 3 are "Favorites", next 5 are "Recent", rest are "All"
    let count = model.contacts.len();
    let recent_start = count.min(3);
    let all_start = (recent_start + 5).min(count);
    let sections = vec![
        ListSection::new("Favorites", 0..recent_start),
        ListSection::new("Recent", recent_start..all_start),
        ListSection::new("All Contacts", all_start..count),
    ];

    // Update selection item order
    let contact_ids: Vec<u64> = model.contacts.iter().map(|c| c.id).collect();
    model.sectioned_list_selection.set_items(contact_ids);

    let list_view = list(|m: &AppModel| &m.contacts)
        .sections(sections)
        .section_header(move |title| section_header(title, theme))
        .row(move |contact, info| {
            let (icon, icon_color) = match info.section {
                Some(0) => (icons::STAR, ICON_STAR),
                Some(1) => (icons::SCHEDULE, ICON_RECENT),
                _ => (icons::PERSON, ICON_CONTACT),
            };
            contact_item(
                contact.name.clone(),
                contact.email.clone(),
                icon,
                icon_color,
                info.selected,
                info.striped,
                theme,
            )
        })
        .label_for(|contact| contact.name.clone())
        .style(ListStyle {
            row_height: 52.0,
            striped: true,
        })
        .selection(|m| &m.sectioned_list_selection)
        .on_action(|state, action| {
            if let RowAction::Select(id, mods) = action {
                state.sectioned_list_selection.select(id, mods);
            }
        })
        .build();

    flex_col((
        label("Sectioned Contacts")
            .text_size(16.0)
            .weight(FontWeight::BOLD)
            .color(theme.text()),
        label("Grouped list with section headers, keyboard navigation")
            .text_size(12.0)
            .color(theme.text_secondary()),
        list_view.flex(1.0),
        // Selection info
        flex_row((
            label(format!(
                "Selected: {} contacts",
                model.sectioned_list_selection.count()
            ))
            .text_size(12.0)
            .color(theme.text_secondary()),
            button(label("Clear"), |model: &mut AppModel| {
                model.sectioned_list_selection.clear();
            }),
        ))
        .gap(16.px()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(8.px())
    .padding(Length::px(16.0))
    .background_color(theme.page_bg())
}
