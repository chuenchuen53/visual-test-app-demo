use gpui_kit::component::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::{Entity, IntoElement, ParentElement, px};

pub(crate) const SIDEBAR_WIDTH: f32 = 325.0;

pub(crate) fn split_page_layout(
    state: &Entity<ResizableState>,
    sidebar: impl IntoElement,
    content: impl IntoElement,
) -> impl IntoElement {
    h_resizable("app-page-split")
        .with_state(state)
        .child(
            resizable_panel()
                .size(px(SIDEBAR_WIDTH))
                .size_range(px(240.0)..px(520.0))
                .child(sidebar),
        )
        .child(resizable_panel().child(content))
}
