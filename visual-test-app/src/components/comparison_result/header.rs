use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, Sizable, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{App, Entity, IntoElement, ParentElement, Styled, div};

use super::state::ComparisonResultView;

pub fn comparison_result_header(
    title: String,
    viewer: &Entity<ComparisonResultView>,
    trailing: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let data = &viewer.read(cx).data;
    let ref_label = format!("{} / {}", data.ref_branch, data.ref_set_name);
    let test_label = format!("{} / {}", data.test_branch, data.test_set_name);
    let story_selected = viewer.read(cx).is_story_selected();
    let viewer_for_summary = viewer.clone();

    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .px_6()
        .pt_4()
        .pb_3()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(div().font_semibold().child(title))
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(ref_label),
                )
                .child(Icon::new(IconName::ArrowRight).small())
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(test_label),
                ),
        )
        .child(
            h_flex()
                .gap_1()
                .when(story_selected, |this| {
                    this.child(
                        Button::new("comparison-show-summary")
                            .ghost()
                            .icon(Icon::new(IconName::List))
                            .accessibility_label("Show summary")
                            .tooltip("Show summary")
                            .on_click(move |_, _, cx| {
                                viewer_for_summary.update(cx, |viewer, cx| viewer.show_summary(cx));
                            }),
                    )
                })
                .child(trailing),
        )
}
