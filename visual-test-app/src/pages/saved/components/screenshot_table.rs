use crate::format::{format_created_at, format_file_size};
use crate::server_api::ScreenshotSetSummary;
use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::ChildElement;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{Disableable, Icon, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Context, ElementId, IntoElement, ParentElement, Styled, div};
use std::collections::BTreeMap;

use super::super::state::SavedPageView;

impl SavedPageView {
    pub(in crate::pages::saved) fn render_screenshot_table(
        &self,
        screenshots: &[ScreenshotSetSummary],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.weak_entity();
        let delete_action_color = cx.theme().danger;
        let disabled_action_color = cx.theme().muted_foreground;
        let view_action_color = cx.theme().info;
        let mut grouped: BTreeMap<String, Vec<ScreenshotSetSummary>> = BTreeMap::new();
        for set in screenshots {
            grouped
                .entry(set.branch.clone())
                .or_default()
                .push(set.clone());
        }

        let mut rows = Vec::new();
        if grouped.is_empty() {
            rows.push(
                TableRow::new()
                    .id("screenshot-empty")
                    .child(TableCell::new().child("No saved set."))
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new())
                    .child(TableCell::new()),
            );
        } else {
            for (branch, sets) in grouped {
                let project = sets
                    .first()
                    .map(|set| set.project.clone())
                    .unwrap_or_default();
                let branch_id = sets
                    .first()
                    .map(|set| set.branch_id.clone())
                    .unwrap_or_default();
                let branch_key = if branch_id.is_empty() {
                    format!("{project}/{branch}")
                } else {
                    branch_id.clone()
                };
                let collapsed = self.collapsed_branches.contains(&branch_key);
                let weak_branch = weak.clone();
                let branch_for_delete = branch.clone();
                let branch_id_for_delete = branch_id.clone();
                let branch_key_for_click = branch_key.clone();
                let weak_delete_branch = weak.clone();
                rows.push(
                    TableRow::new()
                        .id(ElementId::Name(format!("screenshot-branch-{branch_key}").into()))
                        .child(
                            TableCell::new().child(
                                Button::new(ElementId::Name(format!("toggle-branch-{branch_key}").into()))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(if collapsed {
                                        IconName::ChevronRight
                                    } else {
                                        IconName::ChevronDown
                                    }))
                                    .label(branch.clone())
                                    .on_click(move |_, _, cx| {
                                        let _ = weak_branch.update(cx, |this, cx| {
                                            if !this.collapsed_branches.remove(&branch_key_for_click) {
                                                this.collapsed_branches.insert(branch_key_for_click.clone());
                                            }
                                            cx.notify();
                                        });
                                    }),
                            ),
                        )
                        .child(TableCell::new())
                        .child(TableCell::new())
                        .child(TableCell::new())
                        .child(TableCell::new())
                        .child(
                            TableCell::new().child(
                                Button::new(ElementId::Name(format!("delete-branch-{branch_key}").into()))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Trash).text_color(if self.delete_pending {
                                        disabled_action_color
                                    } else {
                                        delete_action_color
                                    }))
                                    .accessibility_label(format!("Delete branch {branch}"))
                                    .disabled(self.delete_pending)
                                    .on_click(move |_, window, cx| {
                                        let branch_id = branch_id_for_delete.clone();
                                        let branch = branch_for_delete.clone();
                                        let weak = weak_delete_branch.clone();
                                        window.open_alert_dialog(cx, move |alert, _, _| {
                                            let branch_id = branch_id.clone();
                                            let branch = branch.clone();
                                            let weak = weak.clone();
                                            alert
                                                .title(format!("Delete branch “{branch}”?"))
                                                .description("This permanently deletes every saved screenshot set in the branch.")
                                                .confirm()
                                                .ok_text("Delete")
                                                .ok_variant(ButtonVariant::Danger)
                                                .on_ok(move |_, _, cx| {
                                                    let _ = weak.update(cx, |this, cx| {
                                                        this.remove_branch(branch_id.clone(), cx)
                                                    });
                                                    true
                                                })
                                        });
                                    }),
                            ),
                        ),
                );

                if !collapsed {
                    for set in sets {
                        let screenshot_key = set.id.clone();
                        let set_for_view = set.clone();
                        let set_for_delete = set.clone();
                        let weak_view = weak.clone();
                        let weak_delete = weak.clone();
                        rows.push(
                            TableRow::new()
                                .id(ElementId::Name(format!("screenshot-row-{screenshot_key}").into()))
                                .child(
                                    TableCell::new().child(
                                        div()
                                            .pl_8()
                                            .flex_shrink_1()
                                            .min_w_0()
                                            .child(set.name.clone()),
                                    ),
                                )
                                .child(TableCell::new().child(format_created_at(&set.created_at)))
                                .child(
                                    TableCell::new().child(format!(
                                        "{}x{}",
                                        set.viewport.width, set.viewport.height
                                    )),
                                )
                                .child(
                                    TableCell::new().child(
                                        h_flex()
                                            .gap_1()
                                            .child(set.story_count.to_string())
                                            .when(set.error_story_count > 0, |this| {
                                                this.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().danger)
                                                        .child(format!("({})", set.error_story_count)),
                                                )
                                            }),
                                    ),
                                )
                                .child(TableCell::new().child(format_file_size(set.size_bytes)))
                                .child(
                                    TableCell::new().child(
                                        h_flex()
                                            .gap_1()
                                            .child(
                                                Button::new(ElementId::Name(format!("view-screenshot-{screenshot_key}").into()))
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(Icon::new(IconName::Eye).text_color(view_action_color))
                                                    .accessibility_label("View screenshot set")
                                                    .on_click(move |_, _, cx| {
                                                        let _ = weak_view.update(cx, |this, cx| {
                                                            this.open_screenshot_set(
                                                                set_for_view.clone(),
                                                                cx,
                                                            )
                                                        });
                                                    }),
                                            )
                                            .child(
                                                Button::new(ElementId::Name(format!("delete-screenshot-{screenshot_key}").into()))
                                                    .ghost()
                                                    .xsmall()
                                                    .icon(Icon::new(IconName::Trash).text_color(if self.delete_pending {
                                                        disabled_action_color
                                                    } else {
                                                        delete_action_color
                                                    }))
                                                    .accessibility_label("Delete screenshot set")
                                                    .disabled(self.delete_pending)
                                                    .on_click(move |_, window, cx| {
                                                        let set = set_for_delete.clone();
                                                        let weak = weak_delete.clone();
                                                        window.open_alert_dialog(cx, move |alert, _, _| {
                                                            let set = set.clone();
                                                            let weak = weak.clone();
                                                            alert
                                                                .title(format!("Delete “{}”?", set.name))
                                                                .description("This permanently deletes the saved screenshot set.")
                                                                .confirm()
                                                                .ok_text("Delete")
                                                                .ok_variant(ButtonVariant::Danger)
                                                                .on_ok(move |_, _, cx| {
                                                                    let _ = weak.update(cx, |this, cx| {
                                                                        this.remove_screenshot_set(
                                                                            set.clone(),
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
            }
        }

        v_flex()
            .gap_2()
            .pb_8()
            .child(div().text_lg().font_semibold().child("Screenshot"))
            .child(
                div()
                    .rounded(cx.theme().radius_lg)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().group_box)
                    .p_2()
                    .child(
                        Table::new()
                            .with_ix(2)
                            .small()
                            .accessibility_label("Saved screenshot sets")
                            .child(
                                TableHeader::new().child(
                                    TableRow::new()
                                        .child(TableHead::new().child("Branch / Set Name"))
                                        .child(TableHead::new().child("Created At"))
                                        .child(TableHead::new().child("Viewport"))
                                        .child(TableHead::new().child("Stories"))
                                        .child(TableHead::new().child("Size"))
                                        .child(TableHead::new().child("Actions")),
                                ),
                            )
                            .child(TableBody::new().children(rows)),
                    ),
            )
    }
}
