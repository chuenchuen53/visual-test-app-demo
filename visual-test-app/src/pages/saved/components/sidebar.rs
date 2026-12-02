use crate::components::explorer::explorer_toolbar;
use crate::components::story_tree::story_tree_row;
use crate::remote_data::RemoteData;
use crate::server_api::ScreenshotSetDetail;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::Input;
use gpui_kit::component::tree::tree;
use gpui_kit::component::{Icon, Sizable, h_flex, v_flex};
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div,
};
use std::collections::HashSet;

use super::super::state::{SavedPageView, SelectedSet};

impl SavedPageView {
    pub(in crate::pages::saved) fn render_left_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(cx.theme().tokens.sidebar)
            .p_2()
            .gap_1()
            .child(self.render_menu_item("menu-comparison", IconName::Eye, "Comparison", 0, cx))
            .child(self.render_menu_item("menu-screenshot", IconName::Camera, "Screenshot", 1, cx))
    }

    pub(in crate::pages::saved) fn render_menu_item(
        &self,
        id: &'static str,
        icon: IconName,
        label: &'static str,
        scroll_item: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hover_bg = {
            let accent: gpui_kit::Background = cx.theme().tokens.accent.into();
            if cx.theme().mode.is_dark() {
                accent.opacity(0.5)
            } else {
                accent
            }
        };

        h_flex()
            .id(id)
            .w_full()
            .h_8()
            .items_center()
            .gap_2()
            .px_2p5()
            .rounded(cx.theme().radius)
            .cursor_pointer()
            .text_color(cx.theme().secondary_foreground)
            .hover(move |this| this.bg(hover_bg))
            .child(Icon::new(icon))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.overview_scroll_handle
                    .scroll_to_top_of_item(scroll_item);
                cx.notify();
            }))
    }

    pub(in crate::pages::saved) fn render_sidebar(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        match &self.selected_set {
            None => self.render_left_menu(cx).into_any_element(),
            Some(SelectedSet::Screenshot(_)) => match self.screenshot_detail.as_ref() {
                Some(RemoteData::Ready(detail)) => self
                    .render_screenshot_explorer(detail, cx)
                    .into_any_element(),
                _ => div()
                    .size_full()
                    .bg(cx.theme().tokens.sidebar)
                    .into_any_element(),
            },
            Some(SelectedSet::Comparison(_)) => self
                .comparison_viewer
                .as_ref()
                .map(|viewer| viewer.read(cx).render_explorer(cx).into_any_element())
                .unwrap_or_else(|| {
                    div()
                        .size_full()
                        .bg(cx.theme().tokens.sidebar)
                        .into_any_element()
                }),
        }
    }

    pub(in crate::pages::saved) fn render_explorer_toolbar(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let expand_weak = cx.weak_entity();
        let collapse_weak = cx.weak_entity();
        explorer_toolbar(
            "saved",
            move |_, _, cx| {
                let _ = expand_weak.update(cx, |this, cx| this.expand_screenshot_tree(cx));
            },
            move |_, _, cx| {
                let _ = collapse_weak.update(cx, |this, cx| this.collapse_screenshot_tree(cx));
            },
        )
    }

    pub(in crate::pages::saved) fn render_screenshot_explorer(
        &self,
        detail: &ScreenshotSetDetail,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.weak_entity();
        let error_story_ids = detail
            .stories
            .iter()
            .filter(|story| story.story_err)
            .map(|story| story.id.clone())
            .collect::<HashSet<_>>();
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().tokens.sidebar)
            .child(self.render_explorer_toolbar(cx))
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.story_search_input)
                        .small()
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    tree(
                        &self.screenshot_tree_state,
                        move |_, entry, selected, _, tree_cx| {
                            let id = entry.item().id.clone();
                            let has_error = error_story_ids.contains(id.as_ref());
                            let weak = weak.clone();
                            story_tree_row(
                                "saved",
                                entry,
                                selected,
                                has_error,
                                tree_cx,
                                move |_, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.select_screenshot_story(id.to_string(), cx)
                                    });
                                },
                            )
                        },
                    )
                    .size_full(),
                ),
            )
    }
}
