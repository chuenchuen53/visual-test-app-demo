use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::format::format_created_at;

pub struct SetListboxItem {
    pub id: String,
    pub name: String,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

type OnSelect = Rc<dyn Fn(&str, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SetListbox {
    id_prefix: &'static str,
    items: Vec<SetListboxItem>,
    selected_id: Option<String>,
    on_select: OnSelect,
}

impl SetListbox {
    pub fn new(
        id_prefix: &'static str,
        items: Vec<SetListboxItem>,
        selected_id: Option<String>,
        on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id_prefix,
            items,
            selected_id,
            on_select: Rc::new(on_select),
        }
    }
}

impl RenderOnce for SetListbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rows = self.items.into_iter().map(|item| {
            let selected = self.selected_id.as_ref() == Some(&item.id);
            let on_select = self.on_select.clone();
            let id = item.id.clone();
            let id_for_click = item.id.clone();
            div()
                .id(ElementId::Name(format!("{}-{}", self.id_prefix, id).into()))
                .w_full()
                .rounded(cx.theme().radius)
                .px_3()
                .py_2()
                .cursor_pointer()
                .when(selected, |this| this.bg(cx.theme().list_active))
                .hover(|this| {
                    if selected {
                        this
                    } else {
                        this.bg(cx.theme().tokens.list_hover)
                    }
                })
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(div().child(item.name.clone()))
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{}x{}", item.viewport_width, item.viewport_height))
                                .child(format_created_at(&item.created_at)),
                        ),
                )
                .on_click(move |_, window, cx| {
                    on_select(&id_for_click, window, cx);
                })
        });

        v_flex()
            .w_full()
            .h(px(316.0))
            .gap_1()
            .p_1()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .overflow_y_scrollbar()
            .id(ElementId::Name(format!("{}-scroll", self.id_prefix).into()))
            .children(rows)
    }
}
