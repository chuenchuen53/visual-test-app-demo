use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Context, IntoElement, ParentElement, Styled, div};

use super::super::state::{SavedPageView, SelectedSet};
use crate::components::comparison_result::comparison_result_header;
use crate::components::image_view::render_image;
use crate::remote_data::RemoteData;
use crate::server_api::{ComparisonStatus, ComparisonSummary, ScreenshotSetSummary};
use crate::server_client::screenshot_image_url;

impl SavedPageView {
    pub(in crate::pages::saved) fn render_content(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        match &self.selected_set {
            None => self.render_overview(cx).into_any_element(),
            Some(SelectedSet::Screenshot(summary)) => self
                .render_screenshot_detail(summary, cx)
                .into_any_element(),
            Some(SelectedSet::Comparison(summary)) => self
                .render_comparison_detail(summary, cx)
                .into_any_element(),
        }
    }

    pub(in crate::pages::saved) fn render_screenshot_detail(
        &self,
        summary: &ScreenshotSetSummary,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let close_weak = cx.weak_entity();
        let body = match self.screenshot_detail.as_ref() {
            Some(RemoteData::Loading) | None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Loading screenshot set…")
                .into_any_element(),
            Some(RemoteData::Failed(error)) => v_flex()
                .p_6()
                .child(
                    Alert::error("screenshot-detail-error", error.clone())
                        .title("Couldn't load screenshot set."),
                )
                .into_any_element(),
            Some(RemoteData::Ready(detail)) => {
                let selected_story = self
                    .selected_screenshot_story
                    .as_ref()
                    .and_then(|id| detail.stories.iter().find(|story| &story.id == id).cloned());
                v_flex()
                    .w_full()
                    .items_center()
                    .gap_3()
                    .px_6()
                    .pb_8()
                    .when_some(selected_story, |this, story| {
                        let url = screenshot_image_url(
                            self.client.base_url(),
                            &detail.summary.id,
                            &story.id,
                        );
                        this.child(render_image(url, 1200.0, cx))
                    })
                    .when(self.selected_screenshot_story.is_none(), |this| {
                        this.child(
                            v_flex()
                                .pt_32()
                                .items_center()
                                .gap_2()
                                .text_color(cx.theme().muted_foreground)
                                .child(Icon::new(IconName::Image).large())
                                .child("Select a story to inspect its image"),
                        )
                    })
                    .into_any_element()
            }
        };

        v_flex()
            .size_full()
            .min_h_0()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .px_6()
                    .pt_4()
                    .pb_3()
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .text_lg()
                            .child(summary.project.clone())
                            .child(Icon::new(IconName::ChevronRight).small())
                            .child(summary.branch.clone())
                            .child(Icon::new(IconName::ChevronRight).small())
                            .child(summary.name.clone()),
                    )
                    .child(
                        Button::new("close-screenshot-set")
                            .ghost()
                            .icon(Icon::new(IconName::X))
                            .accessibility_label("Close saved set")
                            .on_click(move |_, window, cx| {
                                let _ = close_weak
                                    .update(cx, |this, cx| this.close_saved_set(window, cx));
                            }),
                    ),
            )
            .child(div().flex_1().min_h_0().overflow_y_scrollbar().child(body))
    }

    pub(in crate::pages::saved) fn render_comparison_detail(
        &self,
        summary: &ComparisonSummary,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let close_weak = cx.weak_entity();
        let close_button = Button::new("close-comparison-set")
            .ghost()
            .icon(Icon::new(IconName::X))
            .accessibility_label("Close saved set")
            .on_click(move |_, window, cx| {
                let _ = close_weak.update(cx, |this, cx| this.close_saved_set(window, cx));
            });

        let body = v_flex().size_full().min_h_0();
        match self.comparison_detail.as_ref() {
            Some(RemoteData::Loading) | None => body
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_6()
                        .pt_4()
                        .pb_3()
                        .child(
                            div()
                                .font_semibold()
                                .child(format!("{} › {}", summary.project, summary.name)),
                        )
                        .child(close_button),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .text_color(cx.theme().muted_foreground)
                        .child("Loading comparison…"),
                )
                .into_any_element(),
            Some(RemoteData::Failed(error)) => body
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_6()
                        .pt_4()
                        .pb_3()
                        .child(
                            div()
                                .font_semibold()
                                .child(format!("{} › {}", summary.project, summary.name)),
                        )
                        .child(close_button),
                )
                .child(
                    div().p_6().child(
                        Alert::error("comparison-detail-error", error.clone())
                            .title("Couldn't load comparison."),
                    ),
                )
                .into_any_element(),
            Some(RemoteData::Ready(detail)) => {
                if detail.summary.status == ComparisonStatus::Failed {
                    let message = detail
                        .summary
                        .error
                        .clone()
                        .unwrap_or_else(|| "The comparison failed on the server.".to_owned());
                    return body
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .px_6()
                                .pt_4()
                                .pb_3()
                                .child(
                                    div()
                                        .font_semibold()
                                        .child(format!("{} › {}", summary.project, summary.name)),
                                )
                                .child(close_button),
                        )
                        .child(
                            div().p_6().child(
                                Alert::error("comparison-run-error", message)
                                    .title("Comparison failed."),
                            ),
                        )
                        .into_any_element();
                }

                let content = self
                    .comparison_viewer
                    .as_ref()
                    .map(|viewer| viewer.read(cx).render_detail(cx).into_any_element())
                    .unwrap_or_else(|| {
                        div()
                            .p_6()
                            .child(
                                Alert::error(
                                    "comparison-viewer-missing",
                                    "The comparison result is not available.",
                                )
                                .title("Couldn't show comparison."),
                            )
                            .into_any_element()
                    });

                let Some(viewer) = self.comparison_viewer.clone() else {
                    return body.child(content).into_any_element();
                };

                body.child(comparison_result_header(
                    format!("{} › {}", summary.project, summary.name),
                    &viewer,
                    close_button,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .child(div().px_6().pb_8().child(content)),
                )
                .into_any_element()
            }
        }
    }
}
