//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Gallery example demonstrating xilem_extras widgets.
//!
//! The menu bar is xilem_extras' `menu_host`: drawn in the window on every platform,
//! wrapped around the gallery content.

mod app_model;
mod calendar_demo;
mod chart_demo;
mod dropdown_demo;
mod list_demo;
mod mock_data;
mod progress_demo;
mod sectioned_list_demo;
mod stock_chart_demo;
mod table_demo;
mod tabs_demo;
mod tree_demo;
mod tree_view_demo;
mod widgets_demo;

use masonry::layout::{AsUnit, Length};
use xilem::masonry::peniko::Color;
use xilem::style::Style;
use xilem::views::{CrossAxisAlignment, button, flex_col, label, split, zstack};
use xilem::{EventLoop, WidgetView, WindowView, XilemApp, XilemAppParams, window};

use app_model::{AppModel, Page};
use xilem_extras::xilem::components::row_button;
use xilem_extras::xilem::menu_host::{
    LayoutItem, LayoutMenu, MenuColors, MenuLayout, Shortcut, menu_host,
};
use xilem_extras::xilem::sheet::sheet;
use xilem_extras::xilem::theme::Theme;

// Material Symbols font
use xilem_material_icons::FONT_DATA;

// MARK: - Menu builder

/// The gallery's menu bar: plain data, rebuilt with the model so check marks follow it.
fn gallery_menu(model: &AppModel) -> MenuLayout {
    let mut examples = Vec::new();
    for (page, id, title) in Page::MENU {
        examples.push(LayoutItem::command(id, title).checked(model.page == page));
        // Groups: lists and tables, dropdowns, the remaining widgets.
        if matches!(page, Page::Tabs | Page::Dropdown) {
            examples.push(LayoutItem::Separator);
        }
    }
    MenuLayout::new(vec![
        LayoutMenu::new("Examples", examples),
        LayoutMenu::new(
            "Edit",
            vec![
                LayoutItem::command("undo", "Undo").shortcut(Shortcut::primary('Z')),
                LayoutItem::command("redo", "Redo").shortcut(Shortcut::primary_shift('Z')),
                LayoutItem::Separator,
                LayoutItem::command("cut", "Cut").shortcut(Shortcut::primary('X')),
                LayoutItem::command("copy", "Copy").shortcut(Shortcut::primary('C')),
                LayoutItem::command("paste", "Paste").shortcut(Shortcut::primary('V')),
            ],
        ),
        LayoutMenu::new(
            "View",
            vec![
                LayoutItem::command("dark_mode", "Dark Mode").checked(model.dark_mode),
                LayoutItem::command("show_toolbar", "Show Toolbar").checked(model.show_toolbar),
                LayoutItem::Separator,
                LayoutItem::submenu(
                    "Zoom",
                    vec![
                        LayoutItem::command("zoom_in", "Zoom In").shortcut(Shortcut::primary('=')),
                        LayoutItem::command("zoom_out", "Zoom Out")
                            .shortcut(Shortcut::primary('-')),
                        LayoutItem::command("zoom_reset", "Reset Zoom")
                            .shortcut(Shortcut::primary('0')),
                    ],
                ),
            ],
        ),
        LayoutMenu::new(
            "Help",
            vec![
                LayoutItem::command("documentation", "Documentation"),
                LayoutItem::Separator,
                LayoutItem::command("about", "About xilem_extras"),
            ],
        ),
    ])
}

fn nav_button(
    text: &str,
    page: Page,
    current: Page,
    theme: Theme,
) -> impl WidgetView<AppModel> + use<'_> {
    let is_active = page == current;
    let bg = if is_active {
        theme.active_bg()
    } else {
        theme.nav_bg()
    };

    row_button(
        label(text.to_string())
            .text_size(13.0)
            .color(theme.text())
            .padding(Length::px(8.0)),
        move |model: &mut AppModel| {
            model.page = page;
        },
    )
    .hover_bg(theme.hover_bg())
    .background_color(bg)
}

/// Modal content for sheet demo
fn modal_content() -> impl WidgetView<AppModel> {
    flex_col((
        label("Modal Overlay")
            .text_size(14.0)
            .weight(xilem::style::FontWeight::BOLD)
            .color(Color::BLACK),
        label("This is a modal sheet.")
            .text_size(12.0)
            .color(Color::from_rgb8(80, 80, 80)),
        label("Click backdrop or Close button to dismiss.")
            .text_size(10.0)
            .color(Color::from_rgb8(120, 120, 120)),
        button(label("Close").text_size(12.0), |model: &mut AppModel| {
            model.widgets_show_sheet = false;
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(8.0_f64.px())
}

// --- MARK: App view
fn app_logic(model: &mut AppModel) -> impl WidgetView<AppModel> + use<> {
    let current_page = model.page;
    let show_modal = model.widgets_show_sheet;
    let theme = Theme::from_dark(model.dark_mode);

    // Main content area with sidebar
    let main_content = split(
        // Navigation sidebar
        flex_col((
            label("xilem_extras")
                .text_size(14.0)
                .weight(xilem::style::FontWeight::BOLD)
                .color(theme.text()),
            label("Gallery")
                .text_size(12.0)
                .color(theme.text_secondary()),
            nav_button("Tree", Page::Tree, current_page, theme),
            nav_button("Tree View", Page::TreeView, current_page, theme),
            nav_button("List", Page::List, current_page, theme),
            nav_button("Sectioned List", Page::SectionedList, current_page, theme),
            nav_button("Table", Page::Table, current_page, theme),
            nav_button("Tabs", Page::Tabs, current_page, theme),
            nav_button("Dropdown", Page::Dropdown, current_page, theme),
            nav_button("Calendar", Page::Calendar, current_page, theme),
            nav_button("Widgets", Page::Widgets, current_page, theme),
            nav_button("Progress", Page::Progress, current_page, theme),
            nav_button("Chart", Page::Chart, current_page, theme),
            nav_button("Stock Chart", Page::StockChart, current_page, theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(4.px())
        .padding(Length::px(12.0))
        .background_color(theme.nav_bg()),
        // Demo content
        match model.page {
            Page::Tree => tree_demo::tree_demo(model).boxed(),
            Page::TreeView => tree_view_demo::tree_view_demo(model).boxed(),
            Page::List => list_demo::list_demo(model).boxed(),
            Page::SectionedList => sectioned_list_demo::sectioned_list_demo(model).boxed(),
            Page::Table => table_demo::table_demo(model).boxed(),
            Page::Tabs => tabs_demo::tabs_demo(model).boxed(),
            Page::Dropdown => dropdown_demo::dropdown_demo(model).boxed(),
            Page::Calendar => calendar_demo::calendar_demo(model).boxed(),
            Page::Widgets => widgets_demo::widgets_demo(model).boxed(),
            Page::Chart => chart_demo::chart_demo(model).boxed(),
            Page::StockChart => stock_chart_demo::stock_chart_demo(model).boxed(),
            Page::Progress => progress_demo::progress_demo(model).boxed(),
        },
    )
    .split_point_from_start(160.px())
    .min_lengths(120.px(), 200.px())
    .bar_thickness(1.px())
    .solid_bar(true);

    // Wrap with sheet modal if shown
    let content_with_modal = if show_modal {
        zstack((
            main_content,
            sheet(modal_content(), |model: &mut AppModel| {
                model.widgets_show_sheet = false;
            }),
        ))
        .boxed()
    } else {
        main_content.boxed()
    };

    menu_host(
        gallery_menu(model),
        content_with_modal,
        |model: &mut AppModel, id: &str| {
            model.handle_menu_command(id);
        },
    )
    .colors(MenuColors::from_dark(model.dark_mode))
}

/// Window logic function for XilemAppParams::new_with_windows (returns iterator of WindowView)
fn gallery_window_logic(
    model: &mut AppModel,
) -> impl Iterator<Item = WindowView<AppModel>> + use<> {
    let window_size = xilem::winit::dpi::LogicalSize::new(900.0, 600.0);
    let main_window = window(
        model.main_window_id,
        "xilem_extras Gallery",
        app_logic(model),
    )
    .with_options(move |o| o.with_initial_inner_size(window_size))
    .with_exit_on_close(true);

    std::iter::once(main_window)
}

// --- MARK: Application entry point

fn main() {
    let params = XilemAppParams::new_with_windows(AppModel::new(), gallery_window_logic)
        .with_font(FONT_DATA.to_vec());
    // On macOS winit keeps its default App menu (Quit, Hide).
    XilemApp::run(params, EventLoop::with_user_event()).expect("the event loop failed");
}
