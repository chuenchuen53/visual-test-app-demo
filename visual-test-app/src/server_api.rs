use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotSetStatus {
    Uploading,
    Ready,
}

impl ScreenshotSetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploading => "uploading",
            Self::Ready => "ready",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ComparisonStatus {
    Queued,
    Running,
    Ready,
    Failed,
}

impl ComparisonStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum StoryKind {
    Same,
    Added,
    Removed,
    Diff,
    Skip,
}

impl StoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Diff => "diff",
            Self::Skip => "skip",
        }
    }

    pub fn reviewable(self) -> bool {
        matches!(self, Self::Diff | Self::Added | Self::Removed)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogBranch {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogProject {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub branches: Vec<CatalogBranch>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotSetSummary {
    pub id: String,
    pub project_id: String,
    pub branch_id: String,
    pub project: String,
    pub branch: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub viewport: Viewport,
    pub size_bytes: u64,
    pub story_count: u64,
    pub error_story_count: u64,
    pub status: ScreenshotSetStatus,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoryResponse {
    pub id: String,
    pub title: String,
    pub name: String,
    pub tags: Vec<String>,
    pub story_err: bool,
    pub skip: bool,
    pub has_image: bool,
    pub byte_size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotSetDetail {
    #[serde(flatten)]
    pub summary: ScreenshotSetSummary,
    pub stories: Vec<StoryResponse>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonCounts {
    pub same: u64,
    pub added: u64,
    pub removed: u64,
    pub diff: u64,
    pub skip: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCounts {
    pub reviewable: u64,
    pub reviewed: u64,
    pub rejected: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonSummary {
    pub id: String,
    pub project_id: String,
    pub project: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub status: ComparisonStatus,
    pub error: Option<String>,
    pub ref_branch: String,
    pub ref_set_id: String,
    pub ref_set_name: String,
    pub test_branch: String,
    pub test_set_id: String,
    pub test_set_name: String,
    pub viewport: Viewport,
    pub counts: ComparisonCounts,
    pub review: ReviewCounts,
    pub ref_set_missing: bool,
    pub test_set_missing: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonItem {
    pub story_id: String,
    pub title: String,
    pub name: String,
    pub tags: Vec<String>,
    pub kind: StoryKind,
    pub review: Option<Review>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonDetail {
    #[serde(flatten)]
    pub summary: ComparisonSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<ComparisonItem>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateComparisonRequest {
    pub name: String,
    pub ref_set_id: String,
    pub test_set_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub rejected: bool,
    pub comment: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaveReviewRequest {
    pub rejected: bool,
    pub comment: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogResponse {
    pub projects: Vec<CatalogProject>,
    pub screenshot_sets: Vec<ScreenshotSetSummary>,
    pub comparisons: Vec<ComparisonSummary>,
}
