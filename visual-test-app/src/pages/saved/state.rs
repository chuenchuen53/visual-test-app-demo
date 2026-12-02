use crate::app_services::AppServices;
use crate::catalog_store::CatalogStore;
use crate::components::comparison_result::{ComparisonResultData, ComparisonResultView};
use crate::components::story_tree::{build_story_tree, expanded_tree_paths};
use crate::remote_data::RemoteData;
use crate::server_api::{
    ComparisonStatus, ComparisonSummary, ScreenshotSetDetail, ScreenshotSetSummary, StoryResponse,
};
use crate::server_client::ServerClient;
use gpui_kit::component::ResizableState;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tree::{TreeItem, TreeState};
use gpui_kit::{
    App, AppContext, Context, Entity, ScrollHandle, ScrollStrategy, Subscription, Window,
};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) enum SelectedSet {
    Screenshot(ScreenshotSetSummary),
    Comparison(Box<ComparisonSummary>),
}

pub struct SavedPageView {
    pub(super) split_state: Entity<ResizableState>,
    pub(super) catalog: Entity<CatalogStore>,
    pub(super) client: Arc<ServerClient>,
    pub(super) active_project: Option<String>,
    pub(super) selected_set: Option<SelectedSet>,
    pub(super) screenshot_detail: Option<RemoteData<ScreenshotSetDetail>>,
    pub(super) comparison_detail: Option<RemoteData<crate::server_api::ComparisonDetail>>,
    pub(super) selected_screenshot_story: Option<String>,
    pub(super) comparison_viewer: Option<Entity<ComparisonResultView>>,
    pub(super) comparison_viewer_subscription: Option<Subscription>,
    pub(super) collapsed_branches: HashSet<String>,
    pub(super) set_search_input: Entity<InputState>,
    pub(super) story_search_input: Entity<InputState>,
    pub(super) screenshot_tree_state: Entity<TreeState>,
    pub(super) overview_scroll_handle: ScrollHandle,
    pub(super) detail_request: u64,
    pub(super) delete_pending: bool,
    pub(super) mutation_error: Option<String>,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl SavedPageView {
    pub fn new(catalog: Entity<CatalogStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let split_state = cx.global::<AppServices>().split_state.clone();
        let client = cx.global::<AppServices>().server_client.clone();
        let active_project = catalog.read(cx).projects_in_tab.first().cloned();
        let set_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let story_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let screenshot_tree_state = cx.new(|cx| TreeState::new(cx));

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.observe(&catalog, |this, _, cx| {
            this.catalog_changed(cx);
            cx.notify();
        }));
        subscriptions.push(
            cx.subscribe_in(&set_search_input, window, |_this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        );
        subscriptions.push(cx.subscribe_in(
            &story_search_input,
            window,
            |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_screenshot_tree(cx);
                    cx.notify();
                }
            },
        ));

        Self {
            split_state,
            catalog,
            client,
            active_project,
            selected_set: None,
            screenshot_detail: None,
            comparison_detail: None,
            selected_screenshot_story: None,
            comparison_viewer: None,
            comparison_viewer_subscription: None,
            collapsed_branches: HashSet::new(),
            set_search_input,
            story_search_input,
            screenshot_tree_state,
            overview_scroll_handle: ScrollHandle::new(),
            detail_request: 0,
            delete_pending: false,
            mutation_error: None,
            _subscriptions: subscriptions,
        }
    }

    fn catalog_changed(&mut self, cx: &mut Context<Self>) {
        let projects_in_tab = self.catalog.read(cx).projects_in_tab.clone();
        if self
            .active_project
            .as_ref()
            .is_none_or(|project| !projects_in_tab.contains(project))
        {
            self.active_project = projects_in_tab.first().cloned();
            self.clear_selection(cx);
        }
    }

    pub(super) fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |catalog, cx| catalog.refresh(cx));
    }

    pub(super) fn select_project(&mut self, project: String, cx: &mut Context<Self>) {
        self.active_project = Some(project);
        self.clear_selection(cx);
        cx.notify();
    }

    pub(super) fn update_projects_in_tab(&mut self, projects: Vec<String>, cx: &mut Context<Self>) {
        self.catalog
            .update(cx, |catalog, cx| catalog.set_projects_in_tab(projects, cx));
    }

    fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.detail_request += 1;
        self.selected_set = None;
        self.screenshot_detail = None;
        self.comparison_detail = None;
        self.selected_screenshot_story = None;
        self.comparison_viewer = None;
        self.comparison_viewer_subscription = None;
        self.refresh_screenshot_tree(cx);
    }

    pub(super) fn open_screenshot_set(
        &mut self,
        summary: ScreenshotSetSummary,
        cx: &mut Context<Self>,
    ) {
        self.detail_request += 1;
        let revision = self.detail_request;
        let set_id = summary.id.clone();
        self.selected_set = Some(SelectedSet::Screenshot(summary));
        self.screenshot_detail = Some(RemoteData::Loading);
        self.comparison_detail = None;
        self.selected_screenshot_story = None;
        self.comparison_viewer = None;
        self.comparison_viewer_subscription = None;
        self.refresh_screenshot_tree(cx);
        cx.notify();

        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.screenshot_set(&set_id) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if revision != this.detail_request {
                    return;
                }
                this.screenshot_detail = Some(match result {
                    Ok(detail) => RemoteData::Ready(detail),
                    Err(error) => RemoteData::Failed(error),
                });
                this.refresh_screenshot_tree(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_comparison_set(
        &mut self,
        summary: ComparisonSummary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.detail_request += 1;
        let revision = self.detail_request;
        let comparison_id = summary.id.clone();
        self.selected_set = Some(SelectedSet::Comparison(Box::new(summary)));
        self.screenshot_detail = None;
        self.comparison_detail = Some(RemoteData::Loading);
        self.selected_screenshot_story = None;
        self.comparison_viewer = None;
        self.comparison_viewer_subscription = None;
        cx.notify();

        let client = self.client.clone();
        let image_base_url = self.client.base_url().to_owned();
        let viewer_client = self.client.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.comparison_when_terminal(&comparison_id) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if revision != this.detail_request {
                    return;
                }
                match result {
                    Ok(detail) => {
                        if detail.summary.status == ComparisonStatus::Ready {
                            match ComparisonResultData::from_detail(detail.clone(), image_base_url)
                            {
                                Ok(data) => {
                                    let viewer = cx.new(|cx| {
                                        ComparisonResultView::new(data, viewer_client, window, cx)
                                    });
                                    this.comparison_viewer_subscription =
                                        Some(cx.observe_in(&viewer, window, |_, _, _, cx| {
                                            cx.notify()
                                        }));
                                    this.comparison_viewer = Some(viewer);
                                    this.comparison_detail = Some(RemoteData::Ready(detail));
                                }
                                Err(error) => {
                                    this.comparison_detail = Some(RemoteData::Failed(error));
                                }
                            }
                        } else {
                            this.comparison_detail = Some(RemoteData::Ready(detail));
                        }
                    }
                    Err(error) => {
                        this.comparison_detail = Some(RemoteData::Failed(error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn close_saved_set(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_selection(cx);
        self.story_search_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.refresh_catalog(cx);
        cx.notify();
    }

    pub(super) fn filtered_screenshot_stories(
        &self,
        detail: &ScreenshotSetDetail,
        cx: &App,
    ) -> Vec<StoryResponse> {
        let query = self
            .story_search_input
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();
        detail
            .stories
            .iter()
            .filter(|story| {
                query.is_empty()
                    || story.title.to_lowercase().contains(&query)
                    || story.name.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    pub(super) fn expanded_screenshot_paths(&self, cx: &App) -> HashSet<String> {
        expanded_tree_paths(&self.screenshot_tree_state, cx)
    }

    pub(super) fn refresh_screenshot_tree(&mut self, cx: &mut Context<Self>) {
        let expanded_paths = self.expanded_screenshot_paths(cx);
        let Some(detail) = self
            .screenshot_detail
            .as_ref()
            .and_then(RemoteData::as_ready)
        else {
            self.screenshot_tree_state
                .update(cx, |state, cx| state.set_items(Vec::new(), cx));
            return;
        };
        let stories = self.filtered_screenshot_stories(detail, cx);
        let items = build_story_tree(
            stories
                .iter()
                .map(|story| (story.id.clone(), story.title.clone(), story.name.clone())),
            false,
            &expanded_paths,
        );
        self.screenshot_tree_state
            .update(cx, |state, cx| state.set_items(items, cx));
    }

    pub(super) fn expand_screenshot_tree(&mut self, cx: &mut Context<Self>) {
        self.rebuild_screenshot_tree(true, cx);
    }

    pub(super) fn collapse_screenshot_tree(&mut self, cx: &mut Context<Self>) {
        self.rebuild_screenshot_tree(false, cx);
    }

    fn rebuild_screenshot_tree(&mut self, expand_all: bool, cx: &mut Context<Self>) {
        let Some(detail) = self
            .screenshot_detail
            .as_ref()
            .and_then(RemoteData::as_ready)
        else {
            return;
        };
        let stories = self.filtered_screenshot_stories(detail, cx);
        let items = build_story_tree(
            stories
                .iter()
                .map(|story| (story.id.clone(), story.title.clone(), story.name.clone())),
            expand_all,
            &HashSet::new(),
        );
        self.screenshot_tree_state
            .update(cx, |state, cx| state.set_items(items, cx));
    }

    pub(super) fn reveal_screenshot_story(&mut self, story_id: &str, cx: &mut Context<Self>) {
        let item = TreeItem::new(story_id, "");
        self.screenshot_tree_state.update(cx, |state, cx| {
            state.set_selected_item(Some(&item), cx);
            state.reveal_item(&item.id, ScrollStrategy::Nearest, cx);
        });
    }

    pub(super) fn select_screenshot_story(&mut self, story_id: String, cx: &mut Context<Self>) {
        self.reveal_screenshot_story(&story_id, cx);
        self.selected_screenshot_story = Some(story_id);
        cx.notify();
    }

    fn finish_delete(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        self.delete_pending = false;
        match result {
            Ok(()) => {
                self.mutation_error = None;
                self.clear_selection(cx);
                self.refresh_catalog(cx);
            }
            Err(error) => {
                self.mutation_error = Some(error);
            }
        }
        cx.notify();
    }

    fn start_delete(
        &mut self,
        delete: impl FnOnce(Arc<ServerClient>) -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.delete_pending {
            return;
        }
        self.delete_pending = true;
        self.mutation_error = None;
        cx.notify();
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { delete(client) })
                .await;
            let _ = this.update(cx, |this, cx| this.finish_delete(result, cx));
        })
        .detach();
    }

    pub(super) fn remove_screenshot_set(
        &mut self,
        summary: ScreenshotSetSummary,
        cx: &mut Context<Self>,
    ) {
        let id = summary.id;
        self.start_delete(move |client| client.delete_screenshot_set(&id), cx);
    }

    pub(super) fn remove_comparison_set(
        &mut self,
        summary: ComparisonSummary,
        cx: &mut Context<Self>,
    ) {
        let id = summary.id;
        self.start_delete(move |client| client.delete_comparison(&id), cx);
    }

    pub(super) fn remove_branch(&mut self, branch_id: String, cx: &mut Context<Self>) {
        self.start_delete(move |client| client.delete_branch(&branch_id), cx);
    }

    pub(super) fn remove_project(&mut self, project: String, cx: &mut Context<Self>) {
        let project_id = self.catalog.read(cx).catalog.as_ref().and_then(|catalog| {
            catalog
                .projects
                .iter()
                .find(|entry| entry.name == project)
                .map(|entry| entry.id.clone())
        });
        let Some(project_id) = project_id else {
            self.mutation_error =
                Some("The project is no longer in the server catalog.".to_owned());
            cx.notify();
            return;
        };
        self.start_delete(move |client| client.delete_project(&project_id), cx);
    }
}
