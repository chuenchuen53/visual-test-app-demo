use gpui_kit::component::ActiveTheme;
use gpui_kit::component::v_flex;
use gpui_kit::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window};

use crate::app_page::AppPage;
use crate::app_services::AppServices;
use crate::catalog_store::CatalogStore;
use crate::components::app_nav_bar::AppNavBar;
use crate::pages::comparison::ComparisonPageView;
use crate::pages::saved::SavedPageView;

pub struct AppView {
    active_page: AppPage,
    saved_page: Entity<SavedPageView>,
    comparison_page: Entity<ComparisonPageView>,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let server_client = cx.global::<AppServices>().server_client.clone();
        let catalog = cx.new(|cx| CatalogStore::new(server_client, cx));
        let saved_page = cx.new(|cx| SavedPageView::new(catalog.clone(), window, cx));
        let comparison_page = cx.new(|cx| ComparisonPageView::new(catalog.clone(), window, cx));
        Self {
            active_page: AppPage::Saved,
            saved_page,
            comparison_page,
        }
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(AppNavBar::new(
                self.active_page,
                cx.listener(|this, page, _, cx| {
                    this.active_page = *page;
                    cx.notify();
                }),
            ))
            .child(match self.active_page {
                AppPage::Saved => self.saved_page.clone().into_any_element(),
                AppPage::Comparison => self.comparison_page.clone().into_any_element(),
            })
    }
}
