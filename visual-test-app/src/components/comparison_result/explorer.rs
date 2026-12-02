use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::tree;
use gpui_kit::component::{Icon, Sizable, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div,
};
use std::collections::HashMap;

use crate::components::explorer::explorer_toolbar;
use crate::components::story_tree::story_tree_row_with_trailing;
use crate::server_api::StoryKind;

use super::state::{ComparisonResultView, story_kind_label};

const COMPARISON_TYPES: [StoryKind; 5] = [
    StoryKind::Diff,
    StoryKind::Added,
    StoryKind::Removed,
    StoryKind::Same,
    StoryKind::Skip,
];

#[derive(Clone, Copy)]
enum ReviewStatus {
    Approved,
    Rejected,
    Pending,
}

fn review_status_indicator(
    comparison_id: &str,
    story_id: &str,
    status: ReviewStatus,
    cx: &App,
) -> AnyElement {
    let (icon, color, label, accessibility_label) = match status {
        ReviewStatus::Approved => (
            IconName::CircleCheck,
            cx.theme().success,
            "Approved",
            "Review status: approved",
        ),
        ReviewStatus::Rejected => (
            IconName::CircleX,
            cx.theme().danger,
            "Rejected",
            "Review status: rejected",
        ),
        ReviewStatus::Pending => (
            IconName::CircleDashed,
            cx.theme().muted_foreground,
            "Pending review",
            "Review status: pending review",
        ),
    };

    h_flex()
        .id(ElementId::Name(
            format!("comparison-review-status-{comparison_id}-{story_id}").into(),
        ))
        .w_5()
        .justify_center()
        .role(Role::Image)
        .aria_label(accessibility_label)
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .child(Icon::new(icon).small().text_color(color))
        .into_any_element()
}

impl ComparisonResultView {
    pub fn render_explorer(&self, cx: &App) -> impl IntoElement + use<> {
        let weak = self.weak_self();
        let review_statuses = self
            .data
            .items
            .iter()
            .filter(|item| item.kind.reviewable())
            .map(|item| {
                let status = match &item.review {
                    Some(review) if review.rejected => ReviewStatus::Rejected,
                    Some(_) => ReviewStatus::Approved,
                    None => ReviewStatus::Pending,
                };
                (item.story_id.clone(), status)
            })
            .collect::<HashMap<_, _>>();
        let comparison_id = self.data.comparison_id.clone();
        let type_buttons = COMPARISON_TYPES
            .into_iter()
            .map(|kind| {
                let weak = self.weak_self();
                let count = self.data.count(kind);
                Button::new(ElementId::Name(
                    format!("comparison-type-{}", kind.as_str()).into(),
                ))
                .ghost()
                .xsmall()
                .selected(self.comparison_type == kind)
                .label(format!("{} ({count})", story_kind_label(kind)))
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| this.set_type(kind, cx));
                })
            })
            .collect::<Vec<_>>();
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().tokens.sidebar)
            .child(self.render_explorer_toolbar())
            .child(
                div().px_3().pb_2().child(
                    Input::new(&self.search_input)
                        .small()
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_1()
                    .px_3()
                    .pb_2()
                    .children(type_buttons),
            )
            .child(
                div().flex_1().min_h_0().child(
                    tree(&self.tree_state, move |_, entry, selected, _, tree_cx| {
                        let id = entry.item().id.clone();
                        let weak = weak.clone();
                        let status = if entry.is_folder() {
                            None
                        } else {
                            review_statuses.get(id.as_ref()).copied()
                        };
                        let trailing = status.map(|status| {
                            review_status_indicator(&comparison_id, id.as_ref(), status, tree_cx)
                        });
                        story_tree_row_with_trailing(
                            "comparison",
                            entry,
                            selected,
                            false,
                            tree_cx,
                            trailing,
                            move |_, window, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    this.select_story_from_tree(id.to_string(), window, cx)
                                });
                            },
                        )
                    })
                    .size_full(),
                ),
            )
    }

    fn render_explorer_toolbar(&self) -> impl IntoElement + use<> {
        let expand_weak = self.weak_self();
        let collapse_weak = self.weak_self();
        explorer_toolbar(
            "comparison",
            move |_, _, cx| {
                let _ = expand_weak.update(cx, |this, cx| this.expand_tree(cx));
            },
            move |_, _, cx| {
                let _ = collapse_weak.update(cx, |this, cx| this.collapse_tree(cx));
            },
        )
    }
}
