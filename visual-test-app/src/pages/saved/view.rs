use gpui_kit::component::v_flex;
use gpui_kit::{Context, IntoElement, ParentElement, Render, Styled, Window};

use crate::components::split_page_layout::split_page_layout;

use super::state::SavedPageView;

impl Render for SavedPageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().min_h_0().child({
            let sidebar = self.render_sidebar(cx);
            let content = self.render_content(cx);
            split_page_layout(&self.split_state, sidebar, content)
        })
    }
}
