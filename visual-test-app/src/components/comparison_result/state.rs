use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::tree::{TreeItem, TreeState};
use gpui_kit::{
    App, AppContext, Context, Entity, ScrollStrategy, Subscription, WeakEntity, Window,
};
use std::collections::HashSet;
use std::sync::Arc;

use crate::components::story_tree::{build_story_tree, expanded_tree_paths};
use crate::server_api::{ComparisonDetail, ComparisonItem, Review, SaveReviewRequest, StoryKind};
use crate::server_client::{ServerClient, diff_image_url, screenshot_image_url};

#[derive(Clone, Debug)]
pub struct ComparisonResultData {
    pub comparison_id: String,
    pub project: String,
    pub ref_branch: String,
    pub ref_set_id: String,
    pub ref_set_name: String,
    pub test_branch: String,
    pub test_set_id: String,
    pub test_set_name: String,
    pub items: Vec<ComparisonItem>,
    image_base_url: String,
}

impl ComparisonResultData {
    pub fn from_detail(detail: ComparisonDetail, image_base_url: String) -> Result<Self, String> {
        let ComparisonDetail { summary, items } = detail;
        let Some(items) = items else {
            return Err("The server did not return the comparison items.".to_owned());
        };
        Ok(Self {
            comparison_id: summary.id,
            project: summary.project,
            ref_branch: summary.ref_branch,
            ref_set_id: summary.ref_set_id,
            ref_set_name: summary.ref_set_name,
            test_branch: summary.test_branch,
            test_set_id: summary.test_set_id,
            test_set_name: summary.test_set_name,
            items,
            image_base_url,
        })
    }

    pub fn count(&self, kind: StoryKind) -> usize {
        self.items.iter().filter(|item| item.kind == kind).count()
    }

    pub fn item(&self, story_id: &str) -> Option<&ComparisonItem> {
        self.items.iter().find(|item| item.story_id == story_id)
    }

    pub fn set_review(&mut self, story_id: &str, review: Option<Review>) {
        if let Some(item) = self.items.iter_mut().find(|item| item.story_id == story_id) {
            item.review = review;
        }
    }

    pub fn ref_image_url(&self, story_id: &str) -> String {
        screenshot_image_url(&self.image_base_url, &self.ref_set_id, story_id)
    }

    pub fn test_image_url(&self, story_id: &str) -> String {
        screenshot_image_url(&self.image_base_url, &self.test_set_id, story_id)
    }

    pub fn diff_image_url(&self, story_id: &str) -> String {
        diff_image_url(&self.image_base_url, &self.comparison_id, story_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparisonSelection {
    pub kind: StoryKind,
    pub story_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReviewDecision {
    Approved,
    Rejected,
}

impl ReviewDecision {
    fn rejected(self) -> bool {
        matches!(self, Self::Rejected)
    }
}

pub struct ComparisonResultView {
    weak_self: WeakEntity<Self>,
    client: Arc<ServerClient>,
    pub data: ComparisonResultData,
    pub comparison_type: StoryKind,
    pub selected_story: Option<ComparisonSelection>,
    pub diff_view_vertical: bool,
    pub show_diff_image: bool,
    pub(super) review_decision: Option<ReviewDecision>,
    pub review_pending: bool,
    pub review_error: Option<String>,
    pub review_comment_input: Entity<TextareaState>,
    pub search_input: Entity<InputState>,
    pub tree_state: Entity<TreeState>,
    _subscriptions: Vec<Subscription>,
}

impl ComparisonResultView {
    pub fn new(
        data: ComparisonResultData,
        client: Arc<ServerClient>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let review_comment_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder("Comment")
        });
        let tree_state = cx.new(|cx| TreeState::new(cx));
        let subscriptions = vec![
            cx.subscribe_in(&search_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_tree(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&review_comment_input, window, |_this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];

        let mut view = Self {
            weak_self: cx.weak_entity(),
            client,
            data,
            comparison_type: StoryKind::Diff,
            selected_story: None,
            diff_view_vertical: false,
            show_diff_image: false,
            review_decision: None,
            review_pending: false,
            review_error: None,
            review_comment_input,
            search_input,
            tree_state,
            _subscriptions: subscriptions,
        };
        view.refresh_tree(cx);
        view
    }

    pub fn weak_self(&self) -> WeakEntity<Self> {
        self.weak_self.clone()
    }

    pub fn is_story_selected(&self) -> bool {
        self.selected_story.is_some()
    }

    pub fn show_summary(&mut self, cx: &mut Context<Self>) {
        self.selected_story = None;
        cx.notify();
    }

    pub fn set_type(&mut self, kind: StoryKind, cx: &mut Context<Self>) {
        self.comparison_type = kind;
        self.refresh_tree(cx);
        cx.notify();
    }

    pub fn filtered_stories(&self, cx: &App) -> Vec<ComparisonItem> {
        let query = self
            .search_input
            .read(cx)
            .value()
            .to_string()
            .to_lowercase();
        let kind = self.comparison_type;
        self.data
            .items
            .iter()
            .filter(|item| item.kind == kind)
            .filter(|item| {
                query.is_empty()
                    || item.title.to_lowercase().contains(&query)
                    || item.name.to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn expanded_paths(&self, cx: &App) -> HashSet<String> {
        expanded_tree_paths(&self.tree_state, cx)
    }

    pub fn refresh_tree(&mut self, cx: &mut Context<Self>) {
        let expanded_paths = self.expanded_paths(cx);
        let filtered = self.filtered_stories(cx);
        let items = build_story_tree(
            filtered
                .into_iter()
                .map(|item| (item.story_id.clone(), item.title.clone(), item.name.clone())),
            false,
            &expanded_paths,
        );
        self.tree_state
            .update(cx, |state, cx| state.set_items(items, cx));
    }

    pub fn expand_tree(&mut self, cx: &mut Context<Self>) {
        self.rebuild_tree(true, cx);
    }

    pub fn collapse_tree(&mut self, cx: &mut Context<Self>) {
        self.rebuild_tree(false, cx);
    }

    fn rebuild_tree(&mut self, expand_all: bool, cx: &mut Context<Self>) {
        let filtered = self.filtered_stories(cx);
        let items = build_story_tree(
            filtered
                .into_iter()
                .map(|item| (item.story_id.clone(), item.title.clone(), item.name.clone())),
            expand_all,
            &HashSet::new(),
        );
        self.tree_state
            .update(cx, |state, cx| state.set_items(items, cx));
    }

    fn reveal_story(&mut self, story_id: &str, cx: &mut Context<Self>) {
        let item = TreeItem::new(story_id, "");
        self.tree_state.update(cx, |state, cx| {
            state.set_selected_item(Some(&item), cx);
            state.reveal_item(&item.id, ScrollStrategy::Nearest, cx);
        });
    }

    pub fn select_story(
        &mut self,
        kind: StoryKind,
        story_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.comparison_type != kind {
            self.comparison_type = kind;
            self.refresh_tree(cx);
        }
        self.reveal_story(&story_id, cx);
        self.selected_story = Some(ComparisonSelection {
            kind,
            story_id: story_id.clone(),
        });
        self.review_error = None;
        let review = self
            .data
            .item(&story_id)
            .and_then(|item| item.review.clone());
        self.review_decision = review.as_ref().map(|review| {
            if review.rejected {
                ReviewDecision::Rejected
            } else {
                ReviewDecision::Approved
            }
        });
        let comment = review.map(|review| review.comment).unwrap_or_default();
        self.review_comment_input.update(cx, |input, cx| {
            input.set_value(comment, window, cx);
        });
        cx.notify();
    }

    pub fn select_story_from_tree(
        &mut self,
        story_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.comparison_type;
        self.select_story(kind, story_id, window, cx);
    }

    pub(super) fn set_review_decision(&mut self, decision: ReviewDecision, cx: &mut Context<Self>) {
        self.review_decision = Some(decision);
        self.review_error = None;
        cx.notify();
    }

    pub fn review_dirty(&self, cx: &App) -> bool {
        let Some(selection) = &self.selected_story else {
            return false;
        };
        let Some(item) = self.data.item(&selection.story_id) else {
            return false;
        };
        let input = self.review_comment_input.read(cx).value().to_string();
        let decision_rejected = self.review_decision.map(ReviewDecision::rejected);
        match &item.review {
            Some(review) => Some(review.rejected) != decision_rejected || review.comment != input,
            None => decision_rejected.is_some() || !input.is_empty(),
        }
    }

    pub fn save_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_pending {
            return;
        }
        let Some(selection) = self.selected_story.clone() else {
            return;
        };
        if !selection.kind.reviewable() {
            return;
        }
        let Some(decision) = self.review_decision else {
            return;
        };
        let comment = self.review_comment_input.read(cx).value().to_string();
        let request = SaveReviewRequest {
            rejected: decision.rejected(),
            comment,
        };
        self.review_pending = true;
        self.review_error = None;
        cx.notify();

        let client = self.client.clone();
        let comparison_id = self.data.comparison_id.clone();
        let story_id = selection.story_id.clone();
        let request_story_id = story_id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(
                    async move { client.save_review(&comparison_id, &request_story_id, &request) },
                )
                .await;
            let _ = cx.update(|_window, app| {
                let _ = this.update(app, |this, cx| {
                    this.review_pending = false;
                    match result {
                        Ok(review) => {
                            this.data.set_review(&story_id, Some(review));
                            this.review_error = None;
                        }
                        Err(error) => {
                            if this
                                .selected_story
                                .as_ref()
                                .is_some_and(|selection| selection.story_id == story_id)
                            {
                                this.review_error = Some(error);
                            }
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub fn clear_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_pending {
            return;
        }
        let Some(selection) = self.selected_story.clone() else {
            return;
        };
        if !selection.kind.reviewable() {
            return;
        }
        self.review_pending = true;
        self.review_error = None;
        cx.notify();

        let client = self.client.clone();
        let comparison_id = self.data.comparison_id.clone();
        let story_id = selection.story_id.clone();
        let request_story_id = story_id.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.delete_review(&comparison_id, &request_story_id) })
                .await;
            let _ = cx.update(|window, app| {
                let _ = this.update(app, |this, cx| {
                    this.review_pending = false;
                    match result {
                        Ok(()) => {
                            this.data.set_review(&story_id, None);
                            if this
                                .selected_story
                                .as_ref()
                                .is_some_and(|selection| selection.story_id == story_id)
                            {
                                this.review_decision = None;
                                this.review_error = None;
                                this.review_comment_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                            }
                        }
                        Err(error) => {
                            if this
                                .selected_story
                                .as_ref()
                                .is_some_and(|selection| selection.story_id == story_id)
                            {
                                this.review_error = Some(error);
                            }
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }
}

pub fn story_kind_label(kind: StoryKind) -> &'static str {
    match kind {
        StoryKind::Same => "Same",
        StoryKind::Added => "New",
        StoryKind::Removed => "Del",
        StoryKind::Diff => "Diff",
        StoryKind::Skip => "Skip",
    }
}
