use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt;
use gpui_kit::base::RadioGroup;
use gpui_kit::base::Selectable;
use gpui_kit::base::StyledExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{ActiveTheme, ChildElement, Disableable, Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Axis, ElementId, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
};

use crate::components::image_view::render_image;
use crate::server_api::StoryKind;

use super::state::{ComparisonResultView, ComparisonSelection, ReviewDecision, story_kind_label};

impl ComparisonResultView {
    pub fn render_detail(&self, cx: &App) -> impl IntoElement + use<> {
        match &self.selected_story {
            Some(selection) => self.render_images(selection, cx).into_any_element(),
            None => self.render_summary(cx).into_any_element(),
        }
    }

    fn render_summary(&self, cx: &App) -> impl IntoElement + use<> {
        let data = &self.data;
        let story_title = |id: &str| {
            data.item(id)
                .map(|item| format!("{}/{}", item.title, item.name))
                .unwrap_or_else(|| id.to_owned())
        };

        let mut diff_sections = Vec::new();
        for item in data
            .items
            .iter()
            .filter(|item| item.kind == StoryKind::Diff)
        {
            let id = &item.story_id;
            let title = story_title(id);
            let weak_select = self.weak_self();
            let id_for_click = id.clone();
            let ref_url = data.ref_image_url(id);
            let test_url = data.test_image_url(id);
            let diff_url = data.diff_image_url(id);
            diff_sections.push(
                v_flex()
                    .gap_2()
                    .pb_6()
                    .child(
                        Button::new(ElementId::Name(format!("summary-diff-title-{id}").into()))
                            .text()
                            .self_start()
                            .label(title)
                            .on_click(move |_, window, cx| {
                                let _ = weak_select.update(cx, |this, cx| {
                                    this.select_story(
                                        StoryKind::Diff,
                                        id_for_click.clone(),
                                        window,
                                        cx,
                                    )
                                });
                            }),
                    )
                    .child(
                        v_flex()
                            .gap_4()
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_4()
                                    .items_start()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(render_image(ref_url, 560.0, cx)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(render_image(test_url, 560.0, cx)),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_4()
                                    .items_start()
                                    .child(div().flex_1().min_w_0())
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(render_image(diff_url, 560.0, cx)),
                                    ),
                            ),
                    )
                    .into_any_element(),
            );
        }

        let single_section = |kind: StoryKind, use_test: bool| {
            let weak = self.weak_self();
            data.items
                .iter()
                .filter(|item| item.kind == kind)
                .map(|item| {
                    let id = &item.story_id;
                    let title = story_title(id);
                    let weak_select = weak.clone();
                    let id_for_click = id.clone();
                    let url = if use_test {
                        data.test_image_url(id)
                    } else {
                        data.ref_image_url(id)
                    };
                    v_flex()
                        .gap_2()
                        .pb_6()
                        .items_center()
                        .child(
                            Button::new(ElementId::Name(
                                format!("summary-single-title-{}-{id}", kind.as_str()).into(),
                            ))
                            .text()
                            .self_start()
                            .label(title)
                            .on_click(move |_, window, cx| {
                                let _ = weak_select.update(cx, |this, cx| {
                                    this.select_story(kind, id_for_click.clone(), window, cx)
                                });
                            }),
                        )
                        .child(render_image(url, 1120.0, cx))
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        };

        let added = single_section(StoryKind::Added, true);
        let removed = single_section(StoryKind::Removed, false);

        use gpui_kit::component::table::{
            Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
        };

        v_flex()
            .gap_6()
            .child(
                Table::new()
                    .with_ix(3)
                    .small()
                    .accessibility_label("Comparison summary")
                    .child(
                        TableHeader::new().child(
                            TableRow::new()
                                .child(TableHead::new().child("Difference"))
                                .child(TableHead::new().child("Added"))
                                .child(TableHead::new().child("Removed"))
                                .child(TableHead::new().child("Same"))
                                .child(TableHead::new().child("Skip")),
                        ),
                    )
                    .child(
                        TableBody::new().child(
                            TableRow::new()
                                .child(
                                    TableCell::new().child(data.count(StoryKind::Diff).to_string()),
                                )
                                .child(
                                    TableCell::new()
                                        .child(data.count(StoryKind::Added).to_string()),
                                )
                                .child(
                                    TableCell::new()
                                        .child(data.count(StoryKind::Removed).to_string()),
                                )
                                .child(
                                    TableCell::new().child(data.count(StoryKind::Same).to_string()),
                                )
                                .child(
                                    TableCell::new().child(data.count(StoryKind::Skip).to_string()),
                                ),
                        ),
                    ),
            )
            .when(!diff_sections.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap_3()
                        .child(div().text_lg().font_semibold().child("Difference"))
                        .children(diff_sections),
                )
            })
            .when(!added.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap_3()
                        .child(div().text_lg().font_semibold().child("Added"))
                        .children(added),
                )
            })
            .when(!removed.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap_3()
                        .child(div().text_lg().font_semibold().child("Removed"))
                        .children(removed),
                )
            })
    }

    fn render_images(&self, selection: &ComparisonSelection, cx: &App) -> impl IntoElement + use<> {
        let data = &self.data;
        let id = &selection.story_id;
        let kind = selection.kind;
        let ref_url = data.ref_image_url(id);
        let test_url = data.test_image_url(id);
        let diff_url = data.diff_image_url(id);

        let vertical_weak = self.weak_self();
        let horizontal_weak = self.weak_self();
        let original_weak = self.weak_self();
        let diff_weak = self.weak_self();

        let controls = h_flex()
            .justify_end()
            .gap_1()
            .when(kind == StoryKind::Diff, |this| {
                this.child(
                    Button::new("comparison-original")
                        .text()
                        .small()
                        .selected(!self.show_diff_image)
                        .label("Original")
                        .on_click(move |_, _, cx| {
                            let _ = original_weak.update(cx, |this, cx| {
                                this.show_diff_image = false;
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("comparison-diff")
                        .text()
                        .small()
                        .selected(self.show_diff_image)
                        .label("Diff")
                        .on_click(move |_, _, cx| {
                            let _ = diff_weak.update(cx, |this, cx| {
                                this.show_diff_image = true;
                                cx.notify();
                            });
                        }),
                )
            })
            .when(
                matches!(kind, StoryKind::Diff | StoryKind::Same | StoryKind::Skip),
                |this| {
                    this.child(
                        Button::new("comparison-vertical")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Rows2))
                            .accessibility_label("Stack images vertically")
                            .selected(self.diff_view_vertical)
                            .on_click(move |_, _, cx| {
                                let _ = vertical_weak.update(cx, |this, cx| {
                                    this.diff_view_vertical = true;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("comparison-horizontal")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Columns2))
                            .accessibility_label("Show images side by side")
                            .selected(!self.diff_view_vertical)
                            .on_click(move |_, _, cx| {
                                let _ = horizontal_weak.update(cx, |this, cx| {
                                    this.diff_view_vertical = false;
                                    cx.notify();
                                });
                            }),
                    )
                },
            );

        let image_width =
            if matches!(kind, StoryKind::Added | StoryKind::Removed) || self.diff_view_vertical {
                1120.0
            } else {
                560.0
            };
        let first = render_image(ref_url, image_width, cx).into_any_element();
        let second_url = if kind == StoryKind::Diff && self.show_diff_image {
            diff_url
        } else {
            test_url
        };
        let second = render_image(second_url, image_width, cx).into_any_element();

        let images = if matches!(kind, StoryKind::Added | StoryKind::Removed) {
            let only = if kind == StoryKind::Added {
                second
            } else {
                first
            };
            v_flex().items_center().child(only).into_any_element()
        } else if self.diff_view_vertical {
            v_flex()
                .gap_4()
                .items_center()
                .child(first)
                .child(second)
                .into_any_element()
        } else {
            h_flex()
                .gap_4()
                .items_start()
                .child(div().flex_1().min_w_0().child(first))
                .child(div().flex_1().min_w_0().child(second))
                .into_any_element()
        };

        v_flex()
            .gap_3()
            .child(div().text_lg().child(story_kind_label(kind)))
            .child(controls)
            .when_some(
                self.render_review_controls(selection, cx),
                |this, review| this.child(review),
            )
            .child(images)
    }

    fn render_review_controls(
        &self,
        selection: &ComparisonSelection,
        cx: &App,
    ) -> Option<gpui_kit::AnyElement> {
        if !selection.kind.reviewable() {
            return None;
        }
        let item = self.data.item(&selection.story_id)?;
        let comparison_id = self.data.comparison_id.clone();
        let story_id = selection.story_id.clone();
        let approve_weak = self.weak_self();
        let reject_weak = self.weak_self();
        let save_weak = self.weak_self();
        let clear_weak = self.weak_self();
        let dirty = self.review_dirty(cx);
        let pending = self.review_pending;
        let has_review = item.review.is_some();

        Some(
            v_flex()
                .gap_2()
                .p_3()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(div().text_sm().font_semibold().child("Review"))
                .child(
                    RadioGroup::new(ElementId::Name(
                        format!("review-decision-{comparison_id}-{story_id}").into(),
                    ))
                    .axis(Axis::Horizontal)
                    .aria_label("Review decision")
                    .h_flex()
                    .flex_row_dir(cx)
                    .gap_4()
                    .child(
                        Radio::new(ElementId::Name(
                            format!("review-decision-approve-{comparison_id}-{story_id}").into(),
                        ))
                        .label("Approve")
                        .checked(self.review_decision == Some(ReviewDecision::Approved))
                        .disabled(pending)
                        .on_change(move |_, _, cx| {
                            let _ = approve_weak.update(cx, |this, cx| {
                                this.set_review_decision(ReviewDecision::Approved, cx);
                            });
                        }),
                    )
                    .child(
                        Radio::new(ElementId::Name(
                            format!("review-decision-reject-{comparison_id}-{story_id}").into(),
                        ))
                        .label("Reject")
                        .checked(self.review_decision == Some(ReviewDecision::Rejected))
                        .disabled(pending)
                        .on_change(move |_, _, cx| {
                            let _ = reject_weak.update(cx, |this, cx| {
                                this.set_review_decision(ReviewDecision::Rejected, cx);
                            });
                        }),
                    ),
                )
                .child(
                    Textarea::new(&self.review_comment_input)
                        .aria_label("Review comment")
                        .disabled(pending),
                )
                .when_some(self.review_error.clone(), |this, error| {
                    this.child(div().text_sm().text_color(cx.theme().danger).child(error))
                })
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .when(has_review, |this| {
                            this.child(
                                Button::new(ElementId::Name(
                                    format!("review-clear-{comparison_id}-{story_id}").into(),
                                ))
                                .text()
                                .small()
                                .label("Clear review")
                                .disabled(pending)
                                .on_click(move |_, window, cx| {
                                    let _ = clear_weak.update(cx, |this, cx| {
                                        this.clear_review(window, cx);
                                    });
                                }),
                            )
                        })
                        .child(
                            Button::new(ElementId::Name(
                                format!("review-save-{comparison_id}-{story_id}").into(),
                            ))
                            .primary()
                            .small()
                            .label(if pending { "Saving…" } else { "Save review" })
                            .disabled(pending || !dirty || self.review_decision.is_none())
                            .on_click(move |_, window, cx| {
                                let _ = save_weak.update(cx, |this, cx| {
                                    this.save_review(window, cx);
                                });
                            }),
                        ),
                )
                .into_any_element(),
        )
    }
}
