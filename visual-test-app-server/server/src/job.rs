use crate::db;
use crate::db::comparison::{ComparisonRow, CompleteComparisonResult, ItemKindUpdate};
use crate::storage::{ObjectStorage, comparison_prefix, diff_key, screenshot_key};
use bytes::Bytes;
use futures::{StreamExt, TryStreamExt};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use tokio::sync::mpsc;
use visual_test_app_api::StoryKind;
use visual_test_app_engine::{
    ImagePairOutcome, StoryDescriptor, classify_story_sets, compare_image_pair,
};

const PAIR_CONCURRENCY: usize = 4;

pub fn spawn_worker(db: PgPool, storage: ObjectStorage, mut receiver: mpsc::Receiver<()>) {
    tokio::spawn(async move {
        loop {
            match process_next(&db, &storage).await {
                Ok(true) => continue,
                Ok(false) => {
                    if receiver.recv().await.is_none() {
                        break;
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "comparison worker failed to claim work");
                    tokio::select! {
                        _ = receiver.recv() => {}
                        _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
                    }
                }
            }
        }
    });
}

async fn process_next(db: &PgPool, storage: &ObjectStorage) -> sqlx::Result<bool> {
    let Some(comparison) = db::comparison::claim_next_queued(db).await? else {
        return Ok(false);
    };
    process_comparison(db, storage, comparison).await;
    Ok(true)
}

async fn process_comparison(db: &PgPool, storage: &ObjectStorage, comparison: ComparisonRow) {
    let comparison_id = comparison.id.clone();
    if let Err(message) = run_comparison(db, storage, &comparison).await {
        tracing::error!(comparison_id, %message, "comparison failed");
        if let Err(error) = db::comparison::mark_failed(db, &comparison_id, &message).await {
            tracing::error!(comparison_id, %error, "failed to mark comparison as failed");
        }
        delete_comparison_objects_best_effort(storage, &comparison_id).await;
    }
}

async fn run_comparison(
    db: &PgPool,
    storage: &ObjectStorage,
    comparison: &ComparisonRow,
) -> Result<(), String> {
    let reference_set = db::comparison::source_set(db, &comparison.ref_set_id)
        .await
        .map_err(database_job_error)?
        .ok_or_else(|| "The reference screenshot set was deleted.".to_string())?;
    let test_set = db::comparison::source_set(db, &comparison.test_set_id)
        .await
        .map_err(database_job_error)?
        .ok_or_else(|| "The test screenshot set was deleted.".to_string())?;
    if reference_set.status != "ready" || test_set.status != "ready" {
        return Err("A source screenshot set is no longer ready.".to_string());
    }

    let item_rows = db::comparison::list_items(db, &comparison.id)
        .await
        .map_err(database_job_error)?;
    let expected_ids: HashSet<&str> = item_rows
        .iter()
        .map(|item| item.story_id.as_str())
        .collect();
    let reference_stories = db::screenshot_set::list_stories(db, &comparison.ref_set_id)
        .await
        .map_err(database_job_error)?;
    let test_stories = db::screenshot_set::list_stories(db, &comparison.test_set_id)
        .await
        .map_err(database_job_error)?;
    let fetched_ids: HashSet<&str> = reference_stories
        .iter()
        .chain(test_stories.iter())
        .map(|story| story.story_id.as_str())
        .collect();
    if expected_ids != fetched_ids {
        return Err(
            "A source screenshot set was deleted while the comparison was running.".to_string(),
        );
    }

    let reference_descriptors: Vec<StoryDescriptor> = reference_stories
        .iter()
        .map(|story| {
            StoryDescriptor::new(
                story.story_id.clone(),
                story.skip,
                story.byte_size.is_some(),
            )
        })
        .collect();
    let test_descriptors: Vec<StoryDescriptor> = test_stories
        .iter()
        .map(|story| {
            StoryDescriptor::new(
                story.story_id.clone(),
                story.skip,
                story.byte_size.is_some(),
            )
        })
        .collect();
    let plan = classify_story_sets(&reference_descriptors, &test_descriptors);

    let reference_by_id: HashMap<&str, _> = reference_stories
        .iter()
        .map(|story| (story.story_id.as_str(), story))
        .collect();
    let test_by_id: HashMap<&str, _> = test_stories
        .iter()
        .map(|story| (story.story_id.as_str(), story))
        .collect();

    let mut updates = Vec::with_capacity(item_rows.len());
    push_updates(&mut updates, plan.same, StoryKind::Same);
    push_updates(&mut updates, plan.added, StoryKind::Added);
    push_updates(&mut updates, plan.removed, StoryKind::Removed);
    push_updates(&mut updates, plan.skip, StoryKind::Skip);

    let mut pending = Vec::new();
    for story_id in plan.compare {
        let Some(reference_story) = reference_by_id.get(story_id.as_str()) else {
            return Err("A reference story disappeared during the comparison.".to_string());
        };
        let Some(test_story) = test_by_id.get(story_id.as_str()) else {
            return Err("A test story disappeared during the comparison.".to_string());
        };
        pending.push(PendingPair {
            story_id: story_id.clone(),
            reference_key: screenshot_key(
                &reference_story.screenshot_set_id,
                &reference_story.story_id,
            ),
            test_key: screenshot_key(&test_story.screenshot_set_id, &test_story.story_id),
            comparison_id: comparison.id.clone(),
        });
    }

    let pair_updates: Vec<ItemKindUpdate> = futures::stream::iter(pending)
        .map(|pair| {
            let storage = storage.clone();
            async move { process_pair(storage, pair).await }
        })
        .buffer_unordered(PAIR_CONCURRENCY)
        .try_collect()
        .await?;
    updates.extend(pair_updates);

    match db::comparison::mark_ready(db, &comparison.id, &updates)
        .await
        .map_err(database_job_error)?
    {
        CompleteComparisonResult::Ready => Ok(()),
        CompleteComparisonResult::Cancelled => {
            delete_comparison_objects_best_effort(storage, &comparison.id).await;
            Ok(())
        }
    }
}

struct PendingPair {
    story_id: String,
    reference_key: String,
    test_key: String,
    comparison_id: String,
}

async fn process_pair(storage: ObjectStorage, pair: PendingPair) -> Result<ItemKindUpdate, String> {
    let (reference_bytes, test_bytes) = tokio::try_join!(
        download_required(&storage, &pair.reference_key),
        download_required(&storage, &pair.test_key),
    )?;
    let outcome =
        tokio::task::spawn_blocking(move || compare_image_pair(&reference_bytes, &test_bytes))
            .await
            .map_err(|error| format!("the image comparison task failed to complete: {error}"))?;

    match outcome {
        ImagePairOutcome::Identical | ImagePairOutcome::Unreadable => Ok(ItemKindUpdate {
            story_id: pair.story_id,
            kind: StoryKind::Same,
        }),
        ImagePairOutcome::Different { diff_png } => {
            storage
                .put_png(
                    &diff_key(&pair.comparison_id, &pair.story_id),
                    Bytes::from(diff_png),
                )
                .await
                .map_err(|error| format!("failed to upload a diff image: {error}"))?;
            Ok(ItemKindUpdate {
                story_id: pair.story_id,
                kind: StoryKind::Diff,
            })
        }
    }
}

async fn download_required(storage: &ObjectStorage, key: &str) -> Result<Bytes, String> {
    storage
        .get(key)
        .await
        .map_err(|error| format!("failed to download a source image: {error}"))?
        .ok_or_else(|| format!("the source image object is missing: {key}"))
}

fn push_updates(updates: &mut Vec<ItemKindUpdate>, story_ids: Vec<String>, kind: StoryKind) {
    updates.extend(
        story_ids
            .into_iter()
            .map(|story_id| ItemKindUpdate { story_id, kind }),
    );
}

fn database_job_error(error: sqlx::Error) -> String {
    format!("database operation failed while running the comparison: {error}")
}

async fn delete_comparison_objects_best_effort(storage: &ObjectStorage, comparison_id: &str) {
    if let Err(error) = storage
        .delete_prefix(&comparison_prefix(comparison_id))
        .await
    {
        tracing::error!(comparison_id, %error, "failed to delete comparison objects");
    }
}
