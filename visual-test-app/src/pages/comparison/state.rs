use gpui_kit::component::ResizableState;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::{App, AppContext, Context, Entity, Subscription, Window};
use std::sync::Arc;

use super::string_select::StringDelegate;
use crate::app_services::AppServices;
use crate::catalog_store::CatalogStore;
use crate::components::comparison_result::{ComparisonResultData, ComparisonResultView};
use crate::server_api::{ComparisonStatus, CreateComparisonRequest, ScreenshotSetSummary};
use crate::server_client::ServerClient;

pub struct ComparisonPageView {
    pub(super) split_state: Entity<ResizableState>,
    pub(super) catalog: Entity<CatalogStore>,
    pub(super) client: Arc<ServerClient>,
    pub(super) project: Option<String>,
    pub(super) ref_branch: Option<String>,
    pub(super) ref_set_id: Option<String>,
    pub(super) test_branch: Option<String>,
    pub(super) test_set_id: Option<String>,
    pub(super) comparison_name_input: Entity<InputState>,
    pub(super) comparing: bool,
    pub(super) compare_error: Option<String>,
    pub(super) show_result: bool,
    pub(super) viewer: Option<Entity<ComparisonResultView>>,
    pub(super) viewer_subscription: Option<Subscription>,
    pub(super) ref_branch_select: Entity<SelectState<StringDelegate>>,
    pub(super) test_branch_select: Entity<SelectState<StringDelegate>>,
    pub(super) _subscriptions: Vec<gpui_kit::Subscription>,
}

impl ComparisonPageView {
    pub fn new(catalog: Entity<CatalogStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let split_state = cx.global::<AppServices>().split_state.clone();
        let client = cx.global::<AppServices>().server_client.clone();
        let project = catalog.read(cx).projects_in_tab.first().cloned();
        let comparison_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Comparison name"));
        let ref_branch_select =
            cx.new(|cx| SelectState::new(StringDelegate::default(), None, window, cx));
        let test_branch_select =
            cx.new(|cx| SelectState::new(StringDelegate::default(), None, window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&comparison_name_input, window, |_this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.observe_in(&catalog, window, |this, _, window, cx| {
                this.catalog_changed(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&ref_branch_select, window, |this, _, event, _, cx| {
                let SelectEvent::Confirm(value) = event;
                this.ref_branch = value.clone();
                this.ref_set_id = None;
                cx.notify();
            }),
            cx.subscribe_in(&test_branch_select, window, |this, _, event, _, cx| {
                let SelectEvent::Confirm(value) = event;
                this.test_branch = value.clone();
                this.test_set_id = None;
                cx.notify();
            }),
        ];

        let mut view = Self {
            split_state,
            catalog,
            client,
            project,
            comparison_name_input,
            ref_branch: None,
            ref_set_id: None,
            test_branch: None,
            test_set_id: None,
            comparing: false,
            compare_error: None,
            show_result: false,
            viewer: None,
            viewer_subscription: None,
            ref_branch_select,
            test_branch_select,
            _subscriptions: subscriptions,
        };
        view.refresh_branch_items(window, cx);
        view
    }

    fn catalog_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let projects = self.catalog.read(cx).projects_in_tab.clone();
        if self
            .project
            .as_ref()
            .is_none_or(|project| !projects.contains(project))
        {
            self.project = projects.first().cloned();
            self.ref_branch = None;
            self.ref_set_id = None;
            self.test_branch = None;
            self.test_set_id = None;
            for select in [&self.ref_branch_select, &self.test_branch_select] {
                select.update(cx, |select, cx| {
                    select.set_selected_index(None, window, cx);
                });
            }
        }
        self.refresh_branch_items(window, cx);
    }

    pub(super) fn refresh_branch_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let branches = self.branches(cx);
        self.ref_branch_select.update(cx, |select, cx| {
            select.set_items(StringDelegate::from_strings(branches.clone()), window, cx);
        });
        self.test_branch_select.update(cx, |select, cx| {
            select.set_items(StringDelegate::from_strings(branches), window, cx);
        });
    }

    pub(super) fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        self.catalog.update(cx, |catalog, cx| catalog.refresh(cx));
    }

    pub(super) fn select_project(
        &mut self,
        project: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.as_ref() == Some(&project) {
            return;
        }
        self.project = Some(project);
        self.ref_branch = None;
        self.ref_set_id = None;
        self.test_branch = None;
        self.test_set_id = None;
        for select in [&self.ref_branch_select, &self.test_branch_select] {
            select.update(cx, |select, cx| {
                select.set_selected_index(None, window, cx);
            });
        }
        self.refresh_branch_items(window, cx);
        cx.notify();
    }

    pub(super) fn select_ref_set(&mut self, set_id: String, cx: &mut Context<Self>) {
        self.ref_set_id = Some(set_id);
        cx.notify();
    }

    pub(super) fn select_test_set(&mut self, set_id: String, cx: &mut Context<Self>) {
        self.test_set_id = Some(set_id);
        cx.notify();
    }

    pub(super) fn branches(&self, cx: &App) -> Vec<String> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.catalog
            .read(cx)
            .catalog
            .as_ref()
            .and_then(|catalog| {
                catalog
                    .projects
                    .iter()
                    .find(|entry| &entry.name == project)
                    .map(|entry| {
                        entry
                            .branches
                            .iter()
                            .map(|branch| branch.name.clone())
                            .collect::<Vec<_>>()
                    })
            })
            .unwrap_or_default()
    }

    pub(super) fn sets_for_project(&self, cx: &App) -> Vec<ScreenshotSetSummary> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.catalog
            .read(cx)
            .catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .screenshot_sets
                    .iter()
                    .filter(|set| &set.project == project)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn compare_ready(&self, cx: &App) -> bool {
        !self
            .comparison_name_input
            .read(cx)
            .value()
            .trim()
            .is_empty()
            && self.ref_branch.is_some()
            && self.test_branch.is_some()
            && self.ref_set_id.is_some()
            && self.test_set_id.is_some()
            && self.ref_set_id != self.test_set_id
    }

    pub(super) fn compare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.comparing || !self.compare_ready(cx) {
            return;
        }
        let sets = self.sets_for_project(cx);
        let Some(ref_set_id) = self.ref_set_id.clone() else {
            return;
        };
        let Some(test_set_id) = self.test_set_id.clone() else {
            return;
        };
        if !sets.iter().any(|set| set.id == ref_set_id)
            || !sets.iter().any(|set| set.id == test_set_id)
        {
            return;
        }
        let name = self
            .comparison_name_input
            .read(cx)
            .value()
            .trim()
            .to_owned();
        let request = CreateComparisonRequest {
            name,
            ref_set_id,
            test_set_id,
        };

        self.comparing = true;
        self.compare_error = None;
        cx.notify();

        let client = self.client.clone();
        let image_base_url = self.client.base_url().to_owned();
        let viewer_client = self.client.clone();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let created = client.create_comparison(&request)?;
                    client.comparison_when_terminal(&created.id)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.comparing = false;
                match outcome {
                    Ok(detail) => {
                        if detail.summary.status == ComparisonStatus::Ready {
                            match ComparisonResultData::from_detail(detail, image_base_url) {
                                Ok(data) => {
                                    let viewer = cx.new(|cx| {
                                        ComparisonResultView::new(data, viewer_client, window, cx)
                                    });
                                    this.viewer_subscription =
                                        Some(cx.observe_in(&viewer, window, |_, _, _, cx| {
                                            cx.notify()
                                        }));
                                    this.viewer = Some(viewer);
                                    this.show_result = true;
                                    this.compare_error = None;
                                }
                                Err(error) => {
                                    this.compare_error = Some(error);
                                }
                            }
                        } else {
                            this.compare_error = Some(detail.summary.error.unwrap_or_else(|| {
                                "The comparison failed on the server.".to_owned()
                            }));
                        }
                    }
                    Err(error) => {
                        this.compare_error = Some(error);
                    }
                }
                this.catalog.update(cx, |catalog, cx| catalog.refresh(cx));
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        self.show_result = false;
        self.comparing = false;
        self.viewer = None;
        self.viewer_subscription = None;
        cx.notify();
    }
}
