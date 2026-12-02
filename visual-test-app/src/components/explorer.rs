use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Icon, Sizable, h_flex};
use gpui_kit::{App, ClickEvent, ElementId, IntoElement, ParentElement, Styled, Window};

pub fn explorer_toolbar(
    id_prefix: &str,
    on_expand: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_collapse: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_end()
        .gap_1()
        .px_2()
        .py_1()
        .child(
            Button::new(ElementId::Name(format!("{id_prefix}-expand-all").into()))
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::Expand))
                .accessibility_label("Expand all")
                .tooltip("Expand all")
                .on_click(on_expand),
        )
        .child(
            Button::new(ElementId::Name(format!("{id_prefix}-collapse-all").into()))
                .ghost()
                .xsmall()
                .icon(Icon::new(IconName::Shrink))
                .accessibility_label("Collapse all")
                .tooltip("Collapse all")
                .on_click(on_collapse),
        )
}
