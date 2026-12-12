//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Application model for the gallery example.

use chrono::NaiveDate;
use xilem_extras::locale::CalendarLocale;
use xilem_extras::masonry::table::ColumnResizeMode;
use xilem_extras::xilem::selection::{MultiSelection, SingleSelection};
use xilem_extras::xilem::table::{ColumnDef, ColumnWidths, SortDirection, SortOrder, column};
use xilem_extras::xilem::tree::ExpansionState;

use xilem_extras::xilem::tabs::SimpleTab;

use crate::mock_data::{Contact, Cyclist, FileNode, Language};
use crate::tabs_demo::{DemoTab, create_demo_tabs};

/// Current demo page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Tree,
    TreeView,
    List,
    SectionedList,
    Table,
    Tabs,
    Dropdown,
    Calendar,
    Widgets,
    Chart,
    StockChart,
    Progress,
}

impl Page {
    /// Every page with its menu command id and its title in the Examples menu.
    pub const MENU: [(Self, &'static str, &'static str); 12] = [
        (Self::Tree, "tree", "Tree"),
        (Self::TreeView, "tree_view", "Tree View"),
        (Self::List, "list", "List View"),
        (Self::SectionedList, "sectioned_list", "Sectioned List"),
        (Self::Table, "table", "Table (10k)"),
        (Self::Tabs, "tabs", "Tabs"),
        (Self::Dropdown, "dropdown", "Dropdown"),
        (Self::Calendar, "calendar", "Calendar"),
        (Self::Widgets, "widgets", "Widgets"),
        (Self::Progress, "progress", "Progress"),
        (Self::Chart, "chart", "Chart"),
        (Self::StockChart, "stock_chart", "Stock Chart"),
    ];

    /// The page a menu command id navigates to.
    pub fn from_menu_id(id: &str) -> Option<Self> {
        Self::MENU
            .iter()
            .find(|(_, page_id, _)| *page_id == id)
            .map(|(page, _, _)| *page)
    }
}

/// Application state.
pub struct AppModel {
    /// Current demo page.
    pub page: Page,

    // Tree demo state
    pub file_tree: FileNode,
    pub tree_expansion: ExpansionState<String>,
    pub tree_selection: SingleSelection<String>,
    /// Selection of the list showing the selected folder (the list subset of the tree).
    pub folder_list_selection: SingleSelection<String>,
    /// Last node activated by Enter / double-click, surfaced in the demo
    /// label so the user can verify Activate is wired up.
    pub tree_activated: Option<String>,
    /// Id of the node being inline-renamed, or `None` if not editing.
    pub tree_editing: Option<String>,
    /// Buffer text shown in the rename `text_input`.
    pub tree_editing_text: String,

    // List demo state
    pub contacts: Vec<Contact>,
    pub list_selection: MultiSelection<u64>,
    pub sectioned_list_selection: MultiSelection<u64>,

    // Table demo state
    pub last_click_mods: String,

    // Table demo state (virtualized, 10,000 rows)
    pub virtual_cyclists: Vec<Cyclist>,
    pub virtual_table_selection: MultiSelection<u64>,
    pub virtual_table_sort: SortOrder,
    pub virtual_table_columns: Vec<ColumnDef>,
    pub virtual_table_column_widths: ColumnWidths,
    pub virtual_table_resize_mode: ColumnResizeMode,
    /// Column header title language — drives `FlowDirection` auto-detection.
    /// Row content follows this directly (Arabic header ⇒ Arabic content).
    pub virtual_table_header_language: Language,
    /// Whether every column boundary always shows its divider line.
    pub virtual_table_column_dividers: bool,

    // Tabs demo state
    pub demo_tabs: Vec<DemoTab>,
    pub demo_active_tab: usize,
    pub demo_show_tab_nav: bool,

    // NavTabBar demo state
    pub nav_tabs: Vec<SimpleTab>,
    pub nav_active_tab: usize,
    pub nav_show_arrows: bool,

    // Dropdown demo state
    pub menu_last_action: String,
    pub dropdown_selected_index: usize,
    pub dark_mode: bool,
    pub show_toolbar: bool,

    // Calendar demo state
    pub calendar_selected_date: Option<NaiveDate>,
    pub calendar_hour: u8,
    pub calendar_minute: u8,
    pub calendar_locale: CalendarLocale,

    // Widgets demo state
    pub widgets_text_light: String,
    pub widgets_text_dark: String,
    pub widgets_password: String,
    pub widgets_checkbox_1: bool,
    pub widgets_checkbox_2: bool,
    pub widgets_radio_demo: bool,
    pub widgets_show_sheet: bool,

    // Form demo state (settings-style controls)
    pub form_play_sounds: bool,
    pub form_read_receipts: bool,
    /// 0 = Direct messages, 1 = Mentions, 2 = Anything (radio group).
    pub form_notify_about: u8,
    /// Same options as `form_notify_about`, driving the
    /// param_selector variant of the demo so the two styles can
    /// be compared side by side.
    pub form_notify_about_alt: usize,

    // Chart demo state (simple bar/line)
    pub chart_mode: usize, // 0=Bar, 1=Line
    pub chart_show_values: bool,

    // Stock chart demo state
    pub stock_chart_mode: usize,
    pub stock_chart_hover: Option<(String, f64)>,

    // Window ID for xilem window management
    pub main_window_id: masonry_winit::app::WindowId,

    // App lifecycle
    pub app_running: bool,
}

/// Find the node by `path`.
fn find_node<'a>(node: &'a FileNode, target: &str) -> Option<&'a FileNode> {
    if node.path == target {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_node(child, target))
}

/// Find the node's `name` field by `path`. Used to seed the rename buffer.
fn find_node_name(node: &FileNode, target: &str) -> Option<String> {
    find_node(node, target).map(|node| node.name.clone())
}

impl AppModel {
    pub fn new() -> Self {
        use crate::mock_data;

        Self {
            page: Page::default(),

            // Tree
            file_tree: mock_data::mock_file_tree(),
            tree_expansion: ExpansionState::with_expanded([
                ".".to_string(),
                "src".to_string(),
                "src/components".to_string(),
                "tests".to_string(),
            ]),
            tree_selection: SingleSelection::new(),
            folder_list_selection: SingleSelection::new(),
            tree_activated: None,
            tree_editing: None,
            tree_editing_text: String::new(),

            // List
            contacts: mock_data::mock_contacts(),
            list_selection: MultiSelection::new(),
            sectioned_list_selection: MultiSelection::new(),

            // Table
            last_click_mods: "(click a row)".to_string(),

            // Table (virtualized, 10,000 rows for performance testing)
            virtual_cyclists: mock_data::mock_cyclists_large(10_000),
            virtual_table_selection: MultiSelection::new(),
            virtual_table_sort: SortOrder::single("name", SortDirection::Ascending),
            virtual_table_columns: vec![
                column("name", "Name").flex(2.0).build(),
                column("route", "Route").flex(2.0).build(),
                column("distance_km", "Distance").fixed(100.0).build(),
                column("joy_level", "Joy").fixed(60.0).build(),
            ],
            virtual_table_column_widths: ColumnWidths::from_columns(&[
                ("name", 200.0),
                ("route", 200.0),
                ("distance_km", 100.0),
                ("joy_level", 60.0),
            ]),
            virtual_table_resize_mode: ColumnResizeMode::default(),
            virtual_table_header_language: Language::default(),
            virtual_table_column_dividers: false,

            // Tabs
            demo_tabs: create_demo_tabs(),
            demo_active_tab: 0,
            demo_show_tab_nav: true,

            // NavTabBar
            nav_tabs: vec![
                SimpleTab::new("Overview"),
                SimpleTab::new("Details"),
                SimpleTab::new("Settings"),
                SimpleTab::new("History"),
            ],
            nav_active_tab: 0,
            nav_show_arrows: false,

            // Dropdown
            menu_last_action: "(none)".to_string(),
            dropdown_selected_index: 0,
            dark_mode: true,
            show_toolbar: true,

            // Calendar
            calendar_selected_date: None,
            calendar_hour: 12,
            calendar_minute: 0,
            calendar_locale: CalendarLocale::English,

            // Widgets
            widgets_text_light: String::new(),
            widgets_text_dark: String::new(),
            widgets_password: String::new(),
            widgets_checkbox_1: false,
            widgets_checkbox_2: true,
            widgets_radio_demo: true,
            widgets_show_sheet: false,

            // Form
            form_play_sounds: true,
            form_read_receipts: false,
            form_notify_about: 0,
            form_notify_about_alt: 0,

            // Chart (simple bar/line)
            chart_mode: 0,
            chart_show_values: true,

            // Stock chart
            stock_chart_mode: 0,
            stock_chart_hover: None,

            // Window ID
            main_window_id: masonry_winit::app::WindowId::next(),

            // App lifecycle
            app_running: true,
        }
    }

    /// Whether the node with this id is a folder.
    pub fn is_dir(&self, id: &str) -> bool {
        find_node(&self.file_tree, id).is_some_and(|node| node.is_dir)
    }

    /// The children of the selected folder: the list subset of the tree.
    pub fn selected_folder_children(&self) -> &[FileNode] {
        self.tree_selection
            .selected()
            .and_then(|id| find_node(&self.file_tree, id))
            .filter(|node| node.is_dir)
            .map_or(&[], |node| node.children.as_slice())
    }

    // Tree actions
    pub fn toggle_tree_node(&mut self, id: &str) {
        self.tree_expansion.toggle(&id.to_string());
    }

    pub fn select_tree_node(&mut self, id: String) {
        self.tree_selection.set(Some(id));
    }

    /// Begin inline-renaming the node with this id. Seeds the edit buffer
    /// with the node's current name so the text_input shows the same string
    /// the user is about to change.
    pub fn start_editing_tree_node(&mut self, id: &str) {
        if let Some(name) = find_node_name(&self.file_tree, id) {
            self.tree_editing = Some(id.to_string());
            self.tree_editing_text = name;
        }
    }

    /// Apply the rename. The node's `name` becomes `new_name`; identity
    /// (`path`) is preserved so selection / expansion state still points at
    /// the same row.
    pub fn rename_tree_node(&mut self, id: &str, new_name: String) {
        fn rename_in(node: &mut FileNode, target: &str, new_name: &str) -> bool {
            if node.path == target {
                node.name = new_name.to_string();
                return true;
            }
            for child in &mut node.children {
                if rename_in(child, target, new_name) {
                    return true;
                }
            }
            false
        }
        rename_in(&mut self.file_tree, id, &new_name);
        self.tree_editing = None;
        self.tree_editing_text.clear();
    }

    /// Cancel any inline rename in progress.
    pub fn cancel_editing_tree_node(&mut self) {
        self.tree_editing = None;
        self.tree_editing_text.clear();
    }

    /// Remove the node identified by `path` from the file tree. No-op if the
    /// path is empty (the root) or not found.
    pub fn delete_tree_node(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        fn remove_in(node: &mut FileNode, target: &str) -> bool {
            if let Some(pos) = node.children.iter().position(|c| c.path == target) {
                node.children.remove(pos);
                return true;
            }
            for child in &mut node.children {
                if remove_in(child, target) {
                    return true;
                }
            }
            false
        }
        remove_in(&mut self.file_tree, id);
        // Clear selection / activation if it pointed at the removed node.
        if self.tree_selection.selected().map(|s| s.as_str()) == Some(id) {
            self.tree_selection.set(None);
        }
        if self.tree_activated.as_deref() == Some(id) {
            self.tree_activated = None;
        }
    }

    // Tabs actions
    pub fn close_demo_tab(&mut self, index: usize) {
        if index < self.demo_tabs.len() {
            self.demo_tabs.remove(index);
            if self.demo_active_tab >= self.demo_tabs.len() && !self.demo_tabs.is_empty() {
                self.demo_active_tab = self.demo_tabs.len() - 1;
            }
        }
    }

    /// Handles a command chosen in the menu bar, by click or shortcut.
    pub fn handle_menu_command(&mut self, id: &str) {
        if let Some(page) = Page::from_menu_id(id) {
            self.page = page;
            return;
        }
        self.menu_last_action = match id {
            "undo" => "Edit > Undo".to_string(),
            "redo" => "Edit > Redo".to_string(),
            "cut" => "Edit > Cut".to_string(),
            "copy" => "Edit > Copy".to_string(),
            "paste" => "Edit > Paste".to_string(),
            "dark_mode" => {
                self.dark_mode = !self.dark_mode;
                format!("Dark Mode: {}", self.dark_mode)
            }
            "show_toolbar" => {
                self.show_toolbar = !self.show_toolbar;
                format!("Show Toolbar: {}", self.show_toolbar)
            }
            "zoom_in" => "View > Zoom In".to_string(),
            "zoom_out" => "View > Zoom Out".to_string(),
            "zoom_reset" => "View > Reset Zoom".to_string(),
            "documentation" => "Help > Documentation".to_string(),
            "about" => "Help > About".to_string(),
            other => format!("Unknown command: {other}"),
        };
    }
}

impl Default for AppModel {
    fn default() -> Self {
        Self::new()
    }
}

impl xilem::AppState for AppModel {
    fn keep_running(&self) -> bool {
        self.app_running
    }
}
