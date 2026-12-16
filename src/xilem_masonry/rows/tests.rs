//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Behaviour of the list and the tree as an app sees it: real views in a headless window,
//! driven with the pointer and the keyboard.

use std::sync::Arc;

use masonry::testing::TestHarness;
use xilem::core::{
    DynMessage, MessageCtx, MessageResult, ProxyError, RawProxy, SendMessage, View, ViewId,
    ViewPathTracker,
};
use xilem::masonry::core::keyboard::{Key, NamedKey};
use xilem::masonry::core::pointer::{PointerId, PointerInfo, PointerState, PointerType};
use xilem::masonry::core::{
    DefaultProperties, FromDynWidget, PointerButton, PointerEvent, PointerScrollEvent, ScrollDelta,
    TextEvent, Widget, WidgetRef,
};
use xilem::masonry::dpi::PhysicalPosition;
use xilem::masonry::kurbo::{Point, Vec2};
use xilem::masonry::widgets::{Flex, Portal, TextArea};
use xilem::style::Style as _;
use xilem::view::{flex_row, label};
use xilem::{Pod, ViewCtx, WidgetView};

use crate::masonry::list::ListWidget;
use crate::masonry::table::TableWidget;
use crate::masonry::virtual_rows::RowHost;
use crate::xilem::components::disclosure;
use crate::xilem::list::{ListSection, RowAction, list};
use crate::xilem::selection::SingleSelection;
use crate::xilem::table::{ColumnWidths, SortDirection, SortOrder, TableAction, column, table};
use crate::xilem::traits::{CellValue, Keyed, TableRow, TreeNode};
use crate::xilem::tree::{ExpansionState, TreeAction, tree_view};

// --- MARK: A headless app

#[derive(Debug)]
struct NoProxy;

impl RawProxy for NoProxy {
    fn send_message(&self, _: Arc<[ViewId]>, message: SendMessage) -> Result<(), ProxyError> {
        Err(ProxyError::DriverFinished(message))
    }

    fn dyn_debug(&self) -> &dyn std::fmt::Debug {
        self
    }
}

/// What xilem's driver does, for one view without a window.
struct App<V, W = ListWidget>
where
    W: Widget + FromDynWidget,
    V: View<Model, (), ViewCtx, Element = Pod<W>>,
{
    model: Model,
    logic: fn(&mut Model) -> V,
    view: V,
    view_state: V::ViewState,
    ctx: ViewCtx,
    harness: TestHarness<W>,
}

impl<V, W> App<V, W>
where
    W: Widget + FromDynWidget,
    V: View<Model, (), ViewCtx, Element = Pod<W>>,
{
    fn new(mut model: Model, logic: fn(&mut Model) -> V) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap();
        let mut ctx = ViewCtx::new(Arc::new(NoProxy), Arc::new(runtime));
        let view = logic(&mut model);
        let (pod, view_state) = view.build(&mut ctx, &mut model);
        let mut app = Self {
            harness: TestHarness::create_with_size(
                DefaultProperties::default(),
                pod.new_widget,
                (300, 200),
            ),
            model,
            logic,
            view,
            view_state,
            ctx,
        };
        app.settle();
        app
    }

    /// Rebuilds the view, as after a change of the model.
    fn update(&mut self, change: impl FnOnce(&mut Model)) {
        change(&mut self.model);
        self.run_logic();
        self.settle();
    }

    fn run_logic(&mut self) {
        let next = (self.logic)(&mut self.model);
        self.harness.edit_root_widget(|element| {
            next.rebuild(
                &self.view,
                &mut self.view_state,
                &mut self.ctx,
                element,
                &mut self.model,
            );
        });
        self.view = next;
    }

    /// Lays out and handles the widgets' actions until nothing changes any more.
    fn settle(&mut self) {
        for _ in 0..50 {
            let _ = self.harness.redraw();
            let Some((action, widget)) = self.harness.pop_action_erased() else {
                return;
            };
            let Some(path) = self.ctx.get_id_path(widget).cloned() else {
                continue;
            };
            let env = std::mem::take(self.ctx.environment());
            let mut message = MessageCtx::new(env, path, DynMessage(action));
            let result = self.harness.edit_root_widget(|element| {
                self.view
                    .message(&mut self.view_state, &mut message, element, &mut self.model)
            });
            *self.ctx.environment() = message.finish().0;
            match result {
                MessageResult::Action(()) => self.run_logic(),
                MessageResult::RequestRebuild => self.harness.edit_root_widget(|element| {
                    self.view.rebuild(
                        &self.view,
                        &mut self.view_state,
                        &mut self.ctx,
                        element,
                        &mut self.model,
                    );
                }),
                _ => {}
            }
        }
        panic!("the view never settles");
    }

    fn key(&mut self, key: Key) {
        self.harness.process_text_event(TextEvent::key_down(key));
        self.settle();
    }

    fn named(&mut self, key: NamedKey) {
        self.key(Key::Named(key));
    }

    fn letter(&mut self, letter: &str) {
        self.key(Key::Character(letter.into()));
    }
}

impl<V: View<Model, (), ViewCtx, Element = Pod<ListWidget>>> App<V> {
    fn click(&mut self, x: f64, row: usize, button: PointerButton) {
        let y = self.rows(|rows| rows.state().row_y(row) + rows.state().row_height(row) / 2.0);
        self.harness.mouse_move(Point::new(x, y));
        self.harness.mouse_button_press(Some(button));
        self.harness.mouse_button_release(Some(button));
        self.settle();
    }

    fn rows<R>(&mut self, read: impl FnOnce(&crate::masonry::virtual_rows::VirtualRows) -> R) -> R {
        self.harness
            .edit_root_widget(|element| read(element.widget.rows()))
    }

    fn is_in_view(&mut self, row: usize) -> bool {
        self.rows(|rows| {
            let state = rows.state();
            state.row_y(row) >= -0.5
                && state.row_y(row) + state.row_height(row) <= state.viewport_height() + 0.5
        })
    }

    fn focus_rows(&mut self) {
        let tag = self.harness.root_tag();
        self.harness.focus_on(tag);
        self.settle();
    }

    fn rows_have_focus(&self) -> bool {
        self.harness.focused_widget_id() == Some(self.harness.root_id())
    }

    /// The centre of the rename field, if there is one.
    fn rename_field(&mut self) -> Option<Point> {
        fn find(widget: WidgetRef<'_, dyn Widget>) -> Option<Point> {
            if widget.downcast::<TextArea<true>>().is_some() {
                return Some(widget.ctx().bounding_box().center());
            }
            widget.children().into_iter().find_map(find)
        }
        find(self.harness.root_widget().as_dyn())
    }
}

// --- MARK: The model

#[derive(Clone)]
struct Node {
    name: String,
    /// Height of the row's icon: some rows are taller than others.
    icon: f64,
    children: Vec<Node>,
}

fn node(name: &str, children: Vec<Node>) -> Node {
    Node {
        name: name.to_string(),
        icon: 10.0,
        children,
    }
}

impl Keyed for Node {
    type Key = String;
    fn key(&self) -> String {
        self.name.clone()
    }
}

impl TreeNode for Node {
    fn children(&self) -> &[Self] {
        &self.children
    }
    fn label(&self) -> &str {
        &self.name
    }
}

struct Model {
    root: Node,
    expansion: ExpansionState<String>,
    selection: SingleSelection<String>,
    editing: Option<String>,
    log: Vec<(String, TreeAction)>,
}

impl Model {
    fn new(root: Node) -> Self {
        Self {
            expansion: ExpansionState::with_expanded([root.name.clone()]),
            root,
            selection: SingleSelection::new(),
            editing: None,
            log: Vec::new(),
        }
    }

    fn selected(&self) -> Option<&str> {
        self.selection.selected().map(String::as_str)
    }

    fn select(&mut self, name: &str) {
        self.selection.set(Some(name.to_string()));
    }

    fn actions(&mut self) -> Vec<(String, TreeAction)> {
        std::mem::take(&mut self.log)
    }
}

/// `src` (expanded) with the folder `data` and the files `app`, `bar`, `Build`, `core`.
fn small() -> Model {
    let files = ["app", "bar", "Build", "core"].map(|name| node(name, vec![]));
    let mut children = vec![node("data", vec![node("deep", vec![])])];
    children.extend(files);
    Model::new(node("src", children))
}

/// `root` with 400 files; every third row is taller.
fn large() -> Model {
    let children = (0..400)
        .map(|i| Node {
            icon: if i % 3 == 0 { 44.0 } else { 10.0 },
            ..node(&format!("f{i}"), vec![])
        })
        .collect();
    Model::new(node("root", children))
}

fn the_tree(model: &mut Model) -> impl View<Model, (), ViewCtx, Element = Pod<ListWidget>> + use<> {
    tree_view(&model.root, &model.expansion)
        .selection(&model.selection)
        .icon_for(|node: &Node| {
            let icon = label("x").padding(xilem::masonry::properties::Padding::ZERO);
            Some(
                xilem::view::sized_box(icon)
                    .height(xilem::masonry::layout::Length::px(node.icon))
                    .boxed(),
            )
        })
        .editing(model.editing.as_ref(), "new name", |_: &mut Model, _| {})
        .on_action(|model: &mut Model, id, action| {
            match &action {
                TreeAction::Toggle => model.expansion.toggle(id),
                TreeAction::Select => model.selection.set(Some(id.clone())),
                TreeAction::StartEdit => model.editing = Some(id.clone()),
                TreeAction::CommitEdit(_) | TreeAction::CancelEdit => model.editing = None,
                _ => {}
            }
            model.log.push((id.clone(), action));
        })
        .build()
}

// --- MARK: The tree

#[test]
fn a_letter_goes_through_the_rows_starting_with_it() {
    let mut app = App::new(small(), the_tree);
    app.focus_rows();
    for expected in ["bar", "Build", "bar"] {
        app.letter("b");
        assert_eq!(app.model.selected(), Some(expected));
    }
    app.letter("z");
    assert_eq!(
        app.model.selected(),
        Some("bar"),
        "no match: nothing happens"
    );
    app.named(NamedKey::ArrowDown);
    assert_eq!(
        app.model.selected(),
        Some("Build"),
        "the arrows continue there"
    );
}

#[test]
fn tree_keys_expand_collapse_and_walk() {
    let mut app = App::new(small(), the_tree);
    app.focus_rows();
    app.letter("d");
    app.named(NamedKey::ArrowRight);
    assert!(app.model.expansion.is_expanded(&"data".to_string()));
    app.named(NamedKey::ArrowRight);
    assert_eq!(app.model.selected(), Some("deep"));
    app.named(NamedKey::ArrowLeft);
    assert_eq!(app.model.selected(), Some("data"));
    app.named(NamedKey::ArrowLeft);
    assert!(!app.model.expansion.is_expanded(&"data".to_string()));
    app.model.actions();
    app.named(NamedKey::Enter);
    assert_eq!(
        app.model.actions(),
        [("data".into(), TreeAction::DoubleClick)]
    );
}

#[test]
fn a_click_selects_and_the_keyboard_continues_there() {
    let mut app = App::new(small(), the_tree);
    app.click(60.0, 3, PointerButton::Primary);
    assert_eq!(app.model.actions(), [("bar".into(), TreeAction::Select)]);
    assert!(app.rows_have_focus());
    app.named(NamedKey::ArrowDown);
    assert_eq!(app.model.selected(), Some("Build"));
}

#[test]
fn the_chevron_only_toggles() {
    let mut app = App::new(small(), the_tree);
    app.model.select("core");
    app.update(|_| {});
    app.click(26.0, 1, PointerButton::Primary);
    assert_eq!(app.model.actions(), [("data".into(), TreeAction::Toggle)]);
    assert_eq!(app.model.selected(), Some("core"));
    // `core` moved down one row; the keyboard is still on it.
    app.named(NamedKey::ArrowUp);
    assert_eq!(app.model.selected(), Some("Build"));
}

#[test]
fn a_right_click_is_a_context_menu_and_no_selection() {
    let mut app = App::new(small(), the_tree);
    app.click(60.0, 2, PointerButton::Secondary);
    let actions = app.model.actions();
    assert!(
        matches!(&actions[..], [(id, TreeAction::ContextMenu(_))] if id == "app"),
        "{actions:?}"
    );
    assert_eq!(app.model.selected(), None);
}

#[test]
fn a_rename_field_keeps_its_keys() {
    let mut app = App::new(small(), the_tree);
    app.focus_rows();
    app.letter("a");
    app.named(NamedKey::F2);
    assert_eq!(app.model.editing.as_deref(), Some("app"));
    let field = app.rename_field().expect("a rename field");
    app.harness.mouse_move(field);
    app.harness.mouse_button_press(Some(PointerButton::Primary));
    app.harness
        .mouse_button_release(Some(PointerButton::Primary));
    app.settle();
    assert!(!app.rows_have_focus(), "the field has the focus");

    app.model.actions();
    app.letter("b");
    app.letter(" ");
    app.named(NamedKey::ArrowDown);
    assert_eq!(app.model.actions(), [], "typed text is not navigation");
    app.named(NamedKey::Escape);
    assert_eq!(
        app.model.actions(),
        [("app".into(), TreeAction::CancelEdit)]
    );
    assert!(app.rename_field().is_none());
}

#[test]
fn a_selection_made_by_the_app_scrolls_into_view() {
    let mut app = App::new(large(), the_tree);
    app.update(|model| model.select("f300"));
    assert!(app.is_in_view(301));
    app.update(|model| model.select("f2"));
    assert!(app.is_in_view(3));
    app.focus_rows();
    app.named(NamedKey::End);
    assert_eq!(app.model.selected(), Some("f399"));
    assert!(app.is_in_view(400));
}

#[test]
fn the_first_selection_is_in_view_from_the_start() {
    let mut model = large();
    model.select("f250");
    let mut app = App::new(model, the_tree);
    assert!(app.is_in_view(251));
}

#[test]
fn an_unchanged_selection_does_not_scroll() {
    let mut app = App::new(large(), the_tree);
    app.update(|model| model.select("f300"));
    app.harness.mouse_move(Point::new(50.0, 50.0));
    app.harness.mouse_wheel(Vec2::new(0.0, 3000.0));
    app.settle();
    let position = app.rows(|rows| rows.state().scroll_position());
    app.update(|_| {});
    assert_eq!(app.rows(|rows| rows.state().scroll_position()), position);
    assert!(!app.is_in_view(301));
}

// --- MARK: Scroll anchoring

/// The first visible row, its label and its top from the top of the viewport.
fn first_visible(
    app: &mut App<impl View<Model, (), ViewCtx, Element = Pod<ListWidget>>>,
) -> (usize, String, f64) {
    let (row, y) = app.rows(|rows| {
        let state = rows.state();
        let row = state.anchor_row().expect("scrolled away from the top");
        (row, state.row_y(row))
    });
    // Row 0 is `root`, row i is the (i - 1)th child.
    let name = app.model.root.children[row - 1].name.clone();
    (row, name, y)
}

fn scrolled_large() -> App<impl View<Model, (), ViewCtx, Element = Pod<ListWidget>>> {
    let mut app = App::new(large(), the_tree);
    app.harness.mouse_move(Point::new(50.0, 50.0));
    app.harness.mouse_wheel(Vec2::new(0.0, -2005.0));
    app.settle();
    app
}

#[test]
fn rows_added_above_do_not_move_the_view() {
    let mut app = scrolled_large();
    let (row, name, y) = first_visible(&mut app);
    app.update(|model| {
        let added = (0..5).map(|i| node(&format!("new{i}"), vec![]));
        model.root.children.splice(0..0, added);
    });
    let (new_row, new_name, new_y) = first_visible(&mut app);
    assert_eq!(
        (new_row, new_name.as_str(), new_y),
        (row + 5, name.as_str(), y)
    );
}

#[test]
fn a_removed_first_row_gives_way_to_the_next_one() {
    let mut app = scrolled_large();
    let (row, name, _) = first_visible(&mut app);
    let next_y = app.rows(|rows| rows.state().row_y(row + 1));
    let next = app.model.root.children[row].name.clone();
    app.update(|model| model.root.children.retain(|n| n.name != name));
    // The next row moved up by one in the list, and stays where it was on screen.
    assert_eq!(app.model.root.children[row - 1].name, next);
    assert_eq!(app.rows(|rows| rows.state().row_y(row)), next_y);
}

#[test]
fn rows_added_below_the_first_one_leave_it_alone() {
    let mut app = scrolled_large();
    let before = first_visible(&mut app);
    app.update(|model| {
        model
            .root
            .children
            .insert(before.0 + 2, node("new", vec![]))
    });
    assert_eq!(first_visible(&mut app), before);
}

#[test]
fn at_the_top_rows_added_above_come_into_view() {
    let mut app = App::new(large(), the_tree);
    app.update(|model| model.root.children.insert(0, node("new", vec![])));
    assert_eq!(app.rows(|rows| rows.state().scroll_position()), 0.0);
    assert!(app.is_in_view(1));
}

/// So a tree in a scrollable page does not swallow the wheel.
#[test]
fn a_wheel_the_tree_cannot_use_goes_to_its_ancestors() {
    let scroll = |app: &mut App<_>, y: f64| {
        app.harness
            .process_pointer_event(PointerEvent::Scroll(PointerScrollEvent {
                pointer: PointerInfo {
                    pointer_id: Some(PointerId::PRIMARY),
                    persistent_device_id: None,
                    pointer_type: PointerType::Mouse,
                },
                delta: ScrollDelta::PixelDelta(PhysicalPosition { x: 0.0, y }),
                state: PointerState {
                    position: PhysicalPosition { x: 50.0, y: 50.0 },
                    ..Default::default()
                },
            }))
    };
    let mut app = App::new(small(), the_tree);
    assert!(
        !scroll(&mut app, -10.0).is_handled(),
        "everything is in view"
    );
    let mut app = App::new(large(), the_tree);
    assert!(!scroll(&mut app, 10.0).is_handled(), "already at the top");
    assert!(scroll(&mut app, -10.0).is_handled());
    assert_eq!(app.rows(|rows| rows.state().scroll_position()), 10.0);
}

/// In a page that scrolls, a tree is as large as its rows, and no larger.
#[test]
fn a_tree_in_a_scrolling_page_is_as_large_as_its_rows() {
    let mut app = App::new(small(), |model: &mut Model| {
        xilem::view::portal(the_tree(model))
    });
    let mut sizes = || {
        app.harness.edit_root_widget(|mut portal| {
            let tree = Portal::child_mut(&mut portal);
            let content = tree.widget.rows().state().content_height();
            (tree.ctx.border_box().size(), content)
        })
    };
    let (size, content) = sizes();
    assert_eq!(size.height, content);
    assert!(content > 100.0 && content < 200.0, "{content}");
    assert!(size.width > 40.0 && size.width < 150.0, "{}", size.width);
}

#[test]
fn only_rows_near_the_viewport_are_widgets() {
    let mut app = App::new(large(), the_tree);
    let loaded = app.rows(|rows| rows.state().active_range.len());
    assert!(loaded < 60, "{loaded} rows loaded");
    let heights = app.rows(|rows| (rows.state().row_height(1), rows.state().row_height(2)));
    assert!(heights.0 > heights.1 + 10.0, "rows have their own height");
    // Wherever it is scrolled, the rows in view are loaded.
    app.harness.mouse_move(Point::new(50.0, 50.0));
    for _ in 0..80 {
        app.harness.mouse_wheel(Vec2::new(0.0, -137.0));
        app.settle();
        app.rows(|rows| {
            let (visible, loaded) = (rows.state().visible_range(), &rows.state().active_range);
            assert!(loaded.start <= visible.start && visible.end <= loaded.end);
        });
    }
}

#[test]
fn removed_rows_are_gone() {
    let mut app = App::new(large(), the_tree);
    app.update(|model| model.select("f399"));
    app.update(|model| model.root.children.truncate(3));
    assert_eq!(app.rows(|rows| rows.state().item_count()), 4);
    assert_eq!(app.rows(|rows| rows.state().active_range.clone()), 0..4);
    app.focus_rows();
    app.letter("f");
    assert!(app.model.selected().is_some_and(|name| name < "f3"));
    app.update(|model| model.expansion.collapse(&"root".to_string()));
    assert_eq!(app.rows(|rows| rows.state().item_count()), 1);
}

// --- MARK: The list

fn the_list(model: &mut Model) -> impl View<Model, (), ViewCtx, Element = Pod<ListWidget>> + use<> {
    let count = model.root.children.len();
    list(|model: &Model| &model.root.children)
        .row(|node: &Node, _| label(node.name.clone()))
        .label_for(|node| node.name.clone())
        .sections(vec![
            ListSection::new("First", 0..2),
            ListSection::new("Rest", 2..count),
        ])
        .selection(|model| &model.selection)
        .on_action(|model, action| {
            if let RowAction::Select(id, _) = action {
                model.selection.set(Some(id));
            }
        })
        .build()
}

/// Rows: First, data, app, Rest, bar, Build, core.
#[test]
fn the_keyboard_steps_over_section_headers() {
    let mut app = App::new(small(), the_list);
    app.click(20.0, 2, PointerButton::Primary);
    assert_eq!(app.model.selected(), Some("app"));
    app.named(NamedKey::ArrowDown);
    assert_eq!(app.model.selected(), Some("bar"));
    app.named(NamedKey::ArrowUp);
    assert_eq!(app.model.selected(), Some("app"));
    app.named(NamedKey::Home);
    assert_eq!(app.model.selected(), Some("data"));
    app.click(20.0, 3, PointerButton::Primary);
    assert_eq!(
        app.model.selected(),
        Some("data"),
        "a header is no row to select"
    );
}

#[test]
fn the_list_jumps_to_letters_too() {
    let mut app = App::new(small(), the_list);
    app.focus_rows();
    for expected in ["bar", "Build", "bar"] {
        app.letter("B");
        assert_eq!(app.model.selected(), Some(expected));
    }
}

// --- MARK: The table

impl TableRow for Node {
    fn cell(&self, _column: &str) -> CellValue {
        CellValue::Text(self.name.clone())
    }
}

fn the_table(
    model: &mut Model,
) -> impl View<Model, (), ViewCtx, Element = Pod<Portal<TableWidget>>> + use<> {
    table(
        &model.root.children,
        &[column("name", "Name").fixed(150.0).build()],
        &ColumnWidths::new(),
        &model.selection,
        &SortOrder::single("name", SortDirection::Ascending),
        |model: &mut Model, index, _, _, _, _, _| label(model.root.children[index].name.clone()),
        |model: &mut Model, action| {
            if let TableAction::Select(id, _) = action {
                model.selection.set(Some(id));
            }
        },
    )
}

#[test]
fn the_table_jumps_in_the_sorted_column() {
    let mut app = App::new(small(), the_table);
    let table = app
        .harness
        .edit_root_widget(|mut portal| Portal::child_mut(&mut portal).ctx.widget_id());
    let tag = app.harness.make_tag_for_widget::<TableWidget>(table);
    app.harness.focus_on(tag);
    let mut found = Vec::new();
    for _ in 0..3 {
        app.letter("b");
        found.push(app.model.selected().unwrap_or("nothing").to_string());
    }
    assert_eq!(found[0], found[2], "wraps around");
    found.sort();
    assert_eq!(found[0], "Build");
    assert!(found.contains(&"bar".to_string()));
}

/// In a custom row nothing but its own size keeps the arrow narrow.
#[test]
fn the_arrow_is_as_wide_as_its_size_says() {
    let mut app: App<_, Flex> = App::new(small(), |_: &mut Model| {
        flex_row((disclosure(true).size(20.0).build(), label("folder")))
    });
    let _ = app.harness.redraw();
    let row = app.harness.root_widget();
    let arrow = row.children()[0].ctx().border_box().size();
    assert_eq!((arrow.width, arrow.height), (20.0, 20.0));
}
