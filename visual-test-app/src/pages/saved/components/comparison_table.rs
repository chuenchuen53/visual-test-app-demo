use crate::format::format_created_at;
use crate::server_api::{ComparisonStatus, ComparisonSummary};
use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{
    ActiveTheme, ChildElement, Disableable, Icon, Sizable, WindowExt, h_flex, v_flex,
};
use gpui_kit::{Context, ElementId, IntoElement, ParentElement, Styled, div};

use super::super::state::SavedPageView;

impl SavedPageView {
    pub(in crate::pages::saved) fn render_comparison_table(
        &self,
        comparisons: &[ComparisonSummary],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.weak_entity();
        let view_action_color = cx.theme().info;
        let delete_action_color = cx.theme().danger;
        let disabled_action_color = cx.theme().muted_foreground;
        let mut rows = Vec::new();
        if comparisons.is_empty() {
            rows.push(
                TableRow::new()
                    .id("comparison-empty")
                    .child(TableCell::new().child("No saved comparison."))
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new()),
            );
        } else {
            for summary in comparisons {
                let comparison_key = summary.id.clone();
                let summary_for_view = summary.clone();
                let summary_for_delete = summary.clone();
                let weak_view = weak.clone();
                let weak_delete = weak.clone();
                let changed = summary.counts.diff + summary.counts.added + summary.counts.removed;
                rows.push(
                    TableRow::new()
                        .id(ElementId::Name(format!("comparison-row-{comparison_key}").into()))
                        .child(TableCell::new().child(
                            div().flex_shrink_1().min_w_0().child(summary.name.clone()),
                        ))
                        .child(TableCell::new().child(
                            div()
                                .flex_shrink_1()
                                .min_w_0()
                                .child(summary.test_branch.clone()),
                        ))
                        .child(TableCell::new().child(
                            div()
                                .flex_shrink_1()
                                .min_w_0()
                                .child(summary.ref_branch.clone()),
                        ))
                        .child(TableCell::new().child(format_created_at(&summary.created_at)))
                        .child(
                            TableCell::new().child(comparison_status_label(summary.status)),
                        )
                        .child(
                            TableCell::new().child(format!(
                                "{}x{}",
                                summary.viewport.width, summary.viewport.height
                            )),
                        )
                        .child(
                            TableCell::new().child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(changed.to_string())
                                    .child(
                                        Button::new(ElementId::Name(
                                            format!("comparison-change-info-{comparison_key}").into(),
                                        ))
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(IconName::Info))
                                        .accessibility_label("Show change breakdown")
                                        .tooltip(format!(
                                            "Diff: {}\nAdded: {}\nRemoved: {}\nSame: {}\nSkip: {}",
                                            summary.counts.diff,
                                            summary.counts.added,
                                            summary.counts.removed,
                                            summary.counts.same,
                                            summary.counts.skip,
                                        )),
                                    ),
                            ),
                        )
                        .child(
                            TableCell::new().child(
                                h_flex()
                                    .gap_1()
                                    .child(
                                        Button::new(ElementId::Name(format!("view-comparison-{comparison_key}").into()))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(IconName::Eye).text_color(view_action_color))
                                            .accessibility_label("View comparison")
                                            .on_click(move |_, window, cx| {
                                                let _ = weak_view.update(cx, |this, cx| {
                                                    this.open_comparison_set(
                                                        summary_for_view.clone(),
                                                        window,
                                                        cx,
                                                    )
                                                });
                                            }),
                                    )
                                    .child(
                                        Button::new(ElementId::Name(format!("delete-comparison-{comparison_key}").into()))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(IconName::Trash).text_color(if self.delete_pending {
                                                disabled_action_color
                                            } else {
                                                delete_action_color
                                            }))
                                            .accessibility_label("Delete comparison")
                                            .disabled(self.delete_pending)
                                            .on_click(move |_, window, cx| {
                                                let summary = summary_for_delete.clone();
                                                let weak = weak_delete.clone();
                                                window.open_alert_dialog(cx, move |alert, _, _| {
                                                    let summary = summary.clone();
                                                    let weak = weak.clone();
                                                    alert
                                                        .title(format!("Delete “{}”?", summary.name))
                                                        .description("This permanently deletes the saved comparison.")
                                                        .confirm()
                                                        .ok_text("Delete")
                                                        .ok_variant(ButtonVariant::Danger)
                                                        .on_ok(move |_, _, cx| {
                                                            let _ = weak.update(cx, |this, cx| {
                                                                this.remove_comparison_set(
                                                                    summary.clone(),
                                                                    cx,
                                                                )
                                                            });
                                                            true
                                                        })
                                                });
                                            }),
                                    ),
                            ),
                        ),
                );
            }
        }

        v_flex()
            .gap_2()
            .pb_8()
            .child(div().text_lg().font_semibold().child("Comparison"))
            .child(
                div()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().group_box)
                    .p_2()
                    .child(
                        Table::new()
                            .with_ix(1)
                            .small()
                            .accessibility_label("Saved comparisons")
                            .child(
                                TableHeader::new().child(
                                    TableRow::new()
                                        .child(TableHead::new().child("Name"))
                                        .child(TableHead::new().child("Test Branch"))
                                        .child(TableHead::new().child("Ref Branch"))
                                        .child(TableHead::new().child("Created At"))
                                        .child(TableHead::new().child("Status"))
                                        .child(TableHead::new().child("Viewport"))
                                        .child(TableHead::new().child("Change"))
                                        .child(TableHead::new().child("Actions")),
                                ),
                            )
                            .child(TableBody::new().children(rows)),
                    ),
            )
    }
}

fn comparison_status_label(status: ComparisonStatus) -> &'static str {
    match status {
        ComparisonStatus::Queued => "Queued",
        ComparisonStatus::Running => "Running",
        ComparisonStatus::Ready => "Ready",
        ComparisonStatus::Failed => "Failed",
    }
}
