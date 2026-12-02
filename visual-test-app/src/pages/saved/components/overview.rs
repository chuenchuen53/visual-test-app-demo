use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::button::{Button, ButtonVariant};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Disableable, Icon, Sizable, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use super::super::state::SavedPageView;
use super::picker::ProjectPickerView;

impl SavedPageView {
    pub(in crate::pages::saved) fn render_project_tabs(
        &self,
        all_projects: &[String],
        projects_in_tab: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.weak_entity();
        let tabs = projects_in_tab.iter().map(|project| {
            let weak = weak.clone();
            let project_value = project.clone();
            Button::new(ElementId::Name(format!("project-tab-{project}").into()))
                .ghost()
                .small()
                .selected(self.active_project.as_ref() == Some(project))
                .label(project.clone())
                .on_click(move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.select_project(project_value.clone(), cx)
                    });
                })
        });
        let all_projects = all_projects.to_vec();
        let selected_projects = projects_in_tab.to_vec();

        h_flex()
            .w_full()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_hidden()
                    .children(tabs),
            )
            .child(
                Button::new("project-picker")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .accessibility_label("Choose projects")
                    .tooltip("Choose projects")
                    .on_click(cx.listener(move |_this, _, window, cx| {
                        let owner = cx.weak_entity();
                        let picker = cx.new(|_| ProjectPickerView {
                            all_projects: all_projects.clone(),
                            selected_projects: selected_projects.clone(),
                            owner,
                        });
                        window.open_dialog(cx, move |dialog, _, _| {
                            dialog
                                .title("Choose projects")
                                .width(px(520.0))
                                .child(picker.clone())
                        });
                    })),
            )
    }

    pub(in crate::pages::saved) fn render_overview(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (catalog, projects_in_tab, catalog_loading, catalog_error) = {
            let state = self.catalog.read(cx);
            (
                state.catalog.clone(),
                state.projects_in_tab.clone(),
                state.loading,
                state.error.clone(),
            )
        };
        let all_projects = catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .projects
                    .iter()
                    .map(|project| project.name.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let Some(catalog) = catalog else {
            let body = if catalog_loading {
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .text_color(cx.theme().muted_foreground)
                    .child("Loading catalog…")
                    .into_any_element()
            } else {
                let retry_weak = cx.weak_entity();
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .p_6()
                    .child(
                        Alert::error(
                            "catalog-load-error",
                            catalog_error.unwrap_or_else(|| {
                                "The server catalog is not available.".to_owned()
                            }),
                        )
                        .title("Couldn't load catalog."),
                    )
                    .child(
                        Button::new("retry-catalog-load")
                            .primary()
                            .label("Retry")
                            .on_click(move |_, _, cx| {
                                let _ = retry_weak.update(cx, |this, cx| this.refresh_catalog(cx));
                            }),
                    )
                    .into_any_element()
            };
            return v_flex()
                .size_full()
                .child(self.render_project_tabs(&all_projects, &projects_in_tab, cx))
                .child(body)
                .into_any_element();
        };

        let Some(project) = self.active_project.clone() else {
            return v_flex()
                .size_full()
                .child(self.render_project_tabs(&all_projects, &projects_in_tab, cx))
                .child(
                    div().flex_1().min_h_0().child(
                        v_flex()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(Icon::new(IconName::FolderOpen).large())
                            .child(div().text_lg().child("No saved project"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Choose a project with the plus button."),
                            ),
                    ),
                )
                .into_any_element();
        };

        let query = self
            .set_search_input
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();
        let screenshots = catalog
            .screenshot_sets
            .iter()
            .filter(|set| set.project == project)
            .filter(|set| {
                query.is_empty()
                    || set.name.to_lowercase().contains(&query)
                    || set.branch.to_lowercase().contains(&query)
                    || set.viewport.width.to_string().contains(&query)
                    || set.viewport.height.to_string().contains(&query)
            })
            .cloned()
            .collect::<Vec<_>>();
        let comparisons = catalog
            .comparisons
            .iter()
            .filter(|set| set.project == project)
            .filter(|set| {
                query.is_empty()
                    || set.name.to_lowercase().contains(&query)
                    || set.ref_branch.to_lowercase().contains(&query)
                    || set.test_branch.to_lowercase().contains(&query)
                    || set.viewport.width.to_string().contains(&query)
                    || set.viewport.height.to_string().contains(&query)
            })
            .cloned()
            .collect::<Vec<_>>();

        v_flex()
            .size_full()
            .min_h_0()
            .child(self.render_project_tabs(&all_projects, &projects_in_tab, cx))
            .when_some(catalog_error, |this, error| {
                this.child(
                    div().px_6().pt_3().child(
                        Alert::error("catalog-refresh-error", error)
                            .title("Couldn't refresh catalog."),
                    ),
                )
            })
            .when_some(self.mutation_error.clone(), |this, error| {
                this.child(
                    div().px_6().pt_3().child(
                        Alert::error("saved-delete-error", error).title("Delete failed."),
                    ),
                )
            })
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .px_6()
                    .pt_4()
                    .child(
                        div().w(px(260.0)).child(
                            Input::new(&self.set_search_input)
                                .small()
                                .prefix(Icon::new(IconName::Search).small()),
                        ),
                    )
                    .child(
                        Button::new("delete-project")
                            .danger()
                            .outline()
                            .icon(Icon::new(IconName::Trash))
                            .label("Delete Project")
                            .disabled(self.delete_pending)
                            .on_click(cx.listener(move |_this, _, window, cx| {
                                let project = project.clone();
                                let weak = cx.weak_entity();
                                window.open_alert_dialog(cx, move |alert, _, _| {
                                    let project = project.clone();
                                    let weak = weak.clone();
                                    alert
                                        .title(format!("Delete “{project}”?"))
                                        .description("This permanently deletes the project's saved screenshot and comparison sets.")
                                        .confirm()
                                        .ok_text("Delete")
                                        .ok_variant(ButtonVariant::Danger)
                                        .on_ok(move |_, _, cx| {
                                            let _ = weak.update(cx, |this, cx| {
                                                this.remove_project(project.clone(), cx)
                                            });
                                            true
                                        })
                                });
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("overview-scroll")
                    .flex_1()
                    .min_h_0()
                    .px_6()
                    .py_4()
                    .gap_6()
                    .track_scroll(&self.overview_scroll_handle)
                    .overflow_y_scrollbar()
                    .child(self.render_comparison_table(&comparisons, cx))
                    .child(self.render_screenshot_table(&screenshots, cx)),
            )
            .into_any_element()
    }
}
