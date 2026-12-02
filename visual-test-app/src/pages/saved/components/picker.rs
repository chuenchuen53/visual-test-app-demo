use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{WindowExt, h_flex, v_flex};
use gpui_kit::{
    Context, ElementId, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div,
};

use super::super::state::SavedPageView;

pub(in crate::pages::saved) struct ProjectPickerView {
    pub(in crate::pages::saved) all_projects: Vec<String>,
    pub(in crate::pages::saved) selected_projects: Vec<String>,
    pub(in crate::pages::saved) owner: WeakEntity<SavedPageView>,
}

impl Render for ProjectPickerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.all_projects.iter().map(|project| {
            let project_value = project.clone();
            let checked = self.selected_projects.contains(project);
            Checkbox::new(ElementId::Name(format!("project-choice-{project}").into()))
                .checked(checked)
                .label(project.clone())
                .on_change(cx.listener(move |this, checked, _, cx| {
                    if *checked {
                        if !this.selected_projects.contains(&project_value) {
                            this.selected_projects.push(project_value.clone());
                        }
                    } else {
                        this.selected_projects.retain(|item| item != &project_value);
                    }
                    cx.notify();
                }))
        });

        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Choose which projects appear as tabs."),
                    )
                    .children(rows),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-project-picker")
                            .outline()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("confirm-project-picker")
                            .primary()
                            .label("Confirm")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let projects = this.selected_projects.clone();
                                let _ = this.owner.update(cx, |owner, cx| {
                                    owner.update_projects_in_tab(projects, cx)
                                });
                                window.close_dialog(cx);
                            })),
                    ),
            )
    }
}
