use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable;
use gpui_kit::component::Disableable;
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::select::Select;
use gpui_kit::component::{Icon, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Context, ElementId, IntoElement, ParentElement, Render, Styled, Window, div};

use crate::components::comparison_result::comparison_result_header;
use crate::components::split_page_layout::split_page_layout;

use super::components::set_listbox::{SetListbox, SetListboxItem};
use super::state::ComparisonPageView;

impl Render for ComparisonPageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.show_result {
            self.render_result(cx).into_any_element()
        } else {
            self.render_form(cx).into_any_element()
        }
    }
}

impl ComparisonPageView {
    fn render_result(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(viewer) = self.viewer.clone() else {
            let reset_weak = cx.weak_entity();
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_4()
                .child(
                    Alert::error(
                        "comparison-result-missing",
                        "The comparison result is not available.",
                    )
                    .title("Couldn't show comparison."),
                )
                .child(
                    Button::new("comparison-result-back")
                        .primary()
                        .label("New comparison")
                        .on_click(move |_, _, cx| {
                            let _ = reset_weak.update(cx, |this, cx| this.reset(cx));
                        }),
                )
                .into_any_element();
        };
        let data = &viewer.read(cx).data;
        let reset_weak = cx.weak_entity();
        let reset_button = Button::new("comparison-reset")
            .ghost()
            .icon(Icon::new(IconName::Plus))
            .accessibility_label("Start new comparison")
            .tooltip("Start new comparison")
            .on_click(move |_, _, cx| {
                let _ = reset_weak.update(cx, |this, cx| this.reset(cx));
            });
        let header = comparison_result_header(data.project.clone(), &viewer, reset_button, cx);

        let detail = viewer.read(cx).render_detail(cx).into_any_element();
        let content = v_flex().size_full().min_h_0().child(header).child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(div().px_6().pb_8().child(detail)),
        );

        let sidebar = viewer.read(cx).render_explorer(cx).into_any_element();
        div()
            .size_full()
            .min_h_0()
            .child(split_page_layout(&self.split_state, sidebar, content))
            .into_any_element()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (catalog, projects_in_tab, catalog_loading, catalog_error) = {
            let state = self.catalog.read(cx);
            (
                state.catalog.clone(),
                state.projects_in_tab.clone(),
                state.loading,
                state.error.clone(),
            )
        };

        let project_tabs = projects_in_tab
            .iter()
            .map(|project| {
                let active = self.project.as_ref() == Some(project);
                let project_value = project.clone();
                Button::new(ElementId::Name(format!("compare-project-{project}").into()))
                    .ghost()
                    .small()
                    .selected(active)
                    .label(project.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_project(project_value.clone(), window, cx);
                    }))
            })
            .collect::<Vec<_>>();

        let compare_enabled = self.compare_ready(cx) && !self.comparing && catalog.is_some();
        let form_body = if catalog.is_none() {
            if catalog_loading {
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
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
                            "comparison-catalog-error",
                            catalog_error.clone().unwrap_or_else(|| {
                                "The server catalog is not available.".to_owned()
                            }),
                        )
                        .title("Couldn't load catalog."),
                    )
                    .child(
                        Button::new("retry-comparison-catalog")
                            .primary()
                            .label("Retry")
                            .on_click(move |_, _, cx| {
                                let _ = retry_weak.update(cx, |this, cx| this.refresh_catalog(cx));
                            }),
                    )
                    .into_any_element()
            }
        } else {
            v_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .items_center()
                .pt_10()
                .child(
                    v_flex()
                        .w_full()
                        .max_w(gpui_kit::px(700.0))
                        .gap_4()
                        .px_6()
                        .when_some(catalog_error, |this, error| {
                            this.child(
                                Alert::error("comparison-catalog-refresh-error", error)
                                    .title("Couldn't refresh catalog."),
                            )
                        })
                        .when_some(self.compare_error.clone(), |this, error| {
                            this.child(
                                Alert::error("comparison-run-error", error)
                                    .title("Couldn't complete comparison."),
                            )
                        })
                        .child(
                            h_flex()
                                .w_full()
                                .gap_6()
                                .child(div().w(gpui_kit::px(70.0)).flex_shrink_0())
                                .child(div().flex_1().child("Reference Set"))
                                .child(div().flex_1().child("Test Set")),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_6()
                                .child(
                                    div()
                                        .w(gpui_kit::px(70.0))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .child("Branch"),
                                )
                                .child(
                                    div().flex_1().child(
                                        Select::new(&self.ref_branch_select)
                                            .w_full()
                                            .placeholder("Select branch"),
                                    ),
                                )
                                .child(
                                    div().flex_1().child(
                                        Select::new(&self.test_branch_select)
                                            .w_full()
                                            .placeholder("Select branch"),
                                    ),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_start()
                                .gap_6()
                                .child(
                                    div()
                                        .w(gpui_kit::px(70.0))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .child("Set"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(self.render_set_listbox(true, cx)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .child(self.render_set_listbox(false, cx)),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_6()
                                .child(
                                    div()
                                        .w(gpui_kit::px(70.0))
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .child("Name"),
                                )
                                .child(
                                    div().flex_1().min_w_0().child(
                                        Input::new(&self.comparison_name_input)
                                            .id("comparison-name-input")
                                            .aria_label("Comparison name"),
                                    ),
                                ),
                        )
                        .child(
                            h_flex().w_full().justify_end().child(
                                Button::new("run-comparison")
                                    .primary()
                                    .label(if self.comparing {
                                        "Comparing…"
                                    } else {
                                        "Compare"
                                    })
                                    .disabled(!compare_enabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.compare(window, cx);
                                    })),
                            ),
                        ),
                )
                .into_any_element()
        };

        v_flex()
            .size_full()
            .min_h_0()
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .px_4()
                    .pt_4()
                    .children(project_tabs),
            )
            .child(form_body)
    }

    fn render_set_listbox(&self, is_ref: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let branch = if is_ref {
            &self.ref_branch
        } else {
            &self.test_branch
        };
        let items = match branch {
            Some(branch) => self
                .sets_for_project(cx)
                .iter()
                .filter(|set| &set.branch == branch)
                .map(|set| SetListboxItem {
                    id: set.id.clone(),
                    name: set.name.clone(),
                    viewport_width: set.viewport.width,
                    viewport_height: set.viewport.height,
                    created_at: set.created_at,
                })
                .collect::<Vec<_>>(),
            None => Vec::new(),
        };
        let selected = if is_ref {
            self.ref_set_id.clone()
        } else {
            self.test_set_id.clone()
        };
        let weak = cx.weak_entity();
        SetListbox::new(
            if is_ref { "ref-set" } else { "test-set" },
            items,
            selected,
            move |set_id, _, cx| {
                let set_id = set_id.to_owned();
                let _ = weak.update(cx, |this, cx| {
                    if is_ref {
                        this.select_ref_set(set_id, cx);
                    } else {
                        this.select_test_set(set_id, cx);
                    }
                });
            },
        )
    }
}
