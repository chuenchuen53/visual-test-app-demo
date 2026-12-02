use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, h_flex};
use gpui_kit::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div};

use crate::app_page::AppPage;

type OnSelect = Rc<dyn Fn(&AppPage, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AppNavBar {
    active_page: AppPage,
    on_select: OnSelect,
}

impl AppNavBar {
    pub fn new(
        active_page: AppPage,
        on_select: impl Fn(&AppPage, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            active_page,
            on_select: Rc::new(on_select),
        }
    }

    fn nav_button(
        id: &'static str,
        page: AppPage,
        icon: IconName,
        label: &'static str,
        active_page: AppPage,
        on_select: &OnSelect,
    ) -> Button {
        let on_select = on_select.clone();
        Button::new(id)
            .ghost()
            .selected(active_page == page)
            .icon(Icon::new(icon))
            .label(label)
            .on_click(move |_, window, cx| {
                on_select(&page, window, cx);
            })
    }
}

impl RenderOnce for AppNavBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .w_full()
            .h_10()
            .flex_none()
            .items_center()
            .gap_1()
            .px_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Self::nav_button(
                "nav-saved",
                AppPage::Saved,
                IconName::FolderOpen,
                "Saved",
                self.active_page,
                &self.on_select,
            ))
            .child(Self::nav_button(
                "nav-comparison",
                AppPage::Comparison,
                IconName::GitCompareArrows,
                "Comparison",
                self.active_page,
                &self.on_select,
            ))
            .child(div().flex_1())
    }
}
