//! This file is part of the xilem_extras project.
//! (c) 2026 by Jacek Wisniowski
//!
//! This project was released as open source under the
//! Apache License, Version 2.0: http://www.apache.org/licenses/LICENSE-2.0
//! (compatible with the Xilem licence).

//! Xilem view for the menu host: a drawn menu bar around any content view.

use std::marker::PhantomData;

use xilem::core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker};
use xilem::{Pod, ViewCtx, WidgetView};

use crate::masonry::menu_host::{MenuColors, MenuCommand, MenuHost, MenuLayout};

/// Randomly generated view ID for the content.
const CONTENT_VIEW_ID: ViewId = ViewId::new(0x3e_4a_70_57);

/// Xilem view that shows a menu bar above its content.
///
/// Created via [`menu_host`]. Use it as the outermost view of a window so the host
/// is also the window's focus fallback and shortcuts work without focus.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MenuHostView<State, Action, V, F> {
    layout: MenuLayout,
    colors: MenuColors,
    content: V,
    on_command: F,
    phantom: PhantomData<fn(&mut State) -> Action>,
}

/// Wraps `content` in a drawn menu bar showing `layout`.
///
/// `on_command` receives the id of the chosen command, by click or shortcut.
///
/// ```ignore
/// use xilem_extras::xilem::menu_host::{menu_host, LayoutItem, LayoutMenu, MenuLayout, Shortcut};
///
/// fn app(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
///     let layout = MenuLayout::new(vec![
///         LayoutMenu::new("File", vec![
///             LayoutItem::command("quit", "Quit").shortcut(Shortcut::primary('Q')),
///         ]),
///     ]);
///     menu_host(layout, content(state), |state: &mut AppState, id: &str| match id {
///         "quit" => state.running = false,
///         _ => {}
///     })
/// }
/// ```
pub fn menu_host<State, Action, V, F>(
    layout: MenuLayout,
    content: V,
    on_command: F,
) -> MenuHostView<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, &str) -> Action + Send + Sync + 'static,
{
    MenuHostView {
        layout,
        colors: MenuColors::default(),
        content,
        on_command,
        phantom: PhantomData,
    }
}

/// View state for [`MenuHostView`].
pub struct MenuHostViewState<State: 'static, Action: 'static, V: WidgetView<State, Action>> {
    content_state: V::ViewState,
}

impl<State, Action, V, F> MenuHostView<State, Action, V, F> {
    /// Paints the menu with `colors` instead of the default dark palette, e.g.
    /// `MenuColors::from_dark(state.dark_mode)`. A changed palette is applied on rebuild.
    pub fn colors(mut self, colors: MenuColors) -> Self {
        self.colors = colors;
        self
    }
}

impl<State, Action, V, F> ViewMarker for MenuHostView<State, Action, V, F> {}

impl<State, Action, V, F> View<State, Action, ViewCtx> for MenuHostView<State, Action, V, F>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, &str) -> Action + Send + Sync + 'static,
{
    type Element = Pod<MenuHost>;
    type ViewState = MenuHostViewState<State, Action, V>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (content, content_state) =
            ctx.with_id(CONTENT_VIEW_ID, |ctx| self.content.build(ctx, app_state));
        let pod = ctx.with_action_widget(|ctx| {
            ctx.create_pod(
                MenuHost::new(self.layout.clone(), content.new_widget).with_colors(self.colors),
            )
        });
        (pod, MenuHostViewState { content_state })
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        if self.layout != prev.layout {
            MenuHost::set_layout(&mut element, self.layout.clone());
        }
        if self.colors != prev.colors {
            MenuHost::set_colors(&mut element, self.colors);
        }
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.rebuild(
                &prev.content,
                &mut view_state.content_state,
                ctx,
                MenuHost::content_mut(&mut element).downcast(),
                app_state,
            );
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        ctx.with_id(CONTENT_VIEW_ID, |ctx| {
            self.content.teardown(
                &mut view_state.content_state,
                ctx,
                MenuHost::content_mut(&mut element).downcast(),
            );
        });
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(CONTENT_VIEW_ID) => self.content.message(
                &mut view_state.content_state,
                message,
                MenuHost::content_mut(&mut element).downcast(),
                app_state,
            ),
            None => match message.take_message::<MenuCommand>() {
                Some(command) => MessageResult::Action((self.on_command)(app_state, &command.0)),
                None => MessageResult::Stale,
            },
            _ => MessageResult::Stale,
        }
    }
}
