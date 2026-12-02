//! Temporary local-archive importer for the simplified development phase.
//!
//! The public screenshot-set upload API is intentionally absent. Until client
//! upload is designed, this module is the only supported path for putting new
//! screenshot sets into Postgres and Supabase Storage. It accepts the legacy
//! local layout as either a directory tree or a zip archive: each screenshot
//! set is a directory containing `metadata.json` plus sibling `<story-id>.png`
//! files. The importer preserves legacy set ids and `createdAt` values.

use crate::db;
use crate::db::screenshot_set::{ReadyScreenshotSetImport, ReadyStoryImport};
use crate::storage::{ObjectStorage, has_png_signature, screenshot_key, screenshot_set_prefix};
use crate::validation;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures::{StreamExt, TryStreamExt, stream};
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use thiserror::Error;
use visual_test_app_api::Viewport;

const METADATA_LIMIT_BYTES: u64 = 16 * 1024 * 1024;
const IMAGE_LIMIT_BYTES: u64 = 50 * 1024 * 1024;
const TOTAL_IMAGE_LIMIT_BYTES: u64 = 512 * 1024 * 1024;
const UPLOAD_CONCURRENCY: usize = 4;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct ImportError(String);

impl ImportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl From<validation::ValidationError> for ImportError {
    fn from(error: validation::ValidationError) -> Self {
        Self::new(error.message().to_string())
    }
}

#[derive(Clone, Debug)]
pub struct ImportSet {
    pub id: String,
    pub project: String,
    pub branch: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub viewport: Viewport,
    pub stories: Vec<ImportStory>,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct ImportStory {
    pub id: String,
    pub title: String,
    pub name: String,
    pub tags: Vec<String>,
    pub story_err: bool,
    pub skip: bool,
    pub image: Option<Bytes>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ImportOptions {
    pub dry_run: bool,
    pub skip_existing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportSetStatus {
    Imported,
    WouldImport,
    SkippedExisting,
}

impl ImportSetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Imported => "imported",
            Self::WouldImport => "would import",
            Self::SkippedExisting => "skipped existing",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImportSetReport {
    pub id: String,
    pub project: String,
    pub branch: String,
    pub name: String,
    pub status: ImportSetStatus,
    pub story_count: usize,
    pub image_count: usize,
    pub byte_count: u64,
    pub source: String,
}

#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    pub discovered_sets: usize,
    pub imported_sets: usize,
    pub would_import_sets: usize,
    pub skipped_existing_sets: usize,
    pub affected_images: usize,
    pub affected_bytes: u64,
    pub sets: Vec<ImportSetReport>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalScreenshotSetMetadata {
    id: String,
    created_at: String,
    #[serde(default)]
    viewport: Viewport,
    project: String,
    branch: String,
    name: String,
    #[serde(default)]
    story_metadata_list: Vec<LocalStoryMetadata>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalStoryMetadata {
    id: String,
    title: String,
    name: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    story_err: bool,
    #[serde(default)]
    skip: bool,
}

pub fn load_inputs(paths: &[PathBuf]) -> Result<Vec<ImportSet>, ImportError> {
    if paths.is_empty() {
        return Err(ImportError::new(
            "at least one zip archive or directory input is required",
        ));
    }
    let mut total_image_bytes = 0;
    let mut sets = Vec::new();
    for path in paths {
        if path.is_dir() {
            sets.extend(load_directory(path, &mut total_image_bytes)?);
        } else if path.is_file() {
            sets.extend(load_zip(path, &mut total_image_bytes)?);
        } else {
            return Err(ImportError::new(format!(
                "input does not exist or is not a file/directory: {}",
                path.display()
            )));
        }
    }
    sets.sort_by(|first, second| {
        first
            .project
            .cmp(&second.project)
            .then_with(|| first.branch.cmp(&second.branch))
            .then_with(|| first.created_at.cmp(&second.created_at))
            .then_with(|| first.id.cmp(&second.id))
    });
    ensure_unique_set_ids(&sets)?;
    Ok(sets)
}

pub async fn import_sets(
    db: &PgPool,
    storage: &ObjectStorage,
    sets: &[ImportSet],
    options: ImportOptions,
) -> Result<ImportReport, ImportError> {
    ensure_unique_set_ids(sets)?;
    let mut existing_ids = HashSet::new();
    for set in sets {
        validate_import_set(set)?;
        let exists = db::screenshot_set::exists(db, &set.id)
            .await
            .map_err(|error| {
                ImportError::new(format!(
                    "failed to check whether screenshot set '{}' already exists: {error}",
                    set.id
                ))
            })?;
        if exists {
            if !options.skip_existing {
                return Err(ImportError::new(format!(
                    "screenshot set '{}' already exists in the database; use --skip-existing for an idempotent import",
                    set.id
                )));
            }
            existing_ids.insert(set.id.as_str());
        }
    }
    let mut report = ImportReport {
        discovered_sets: sets.len(),
        ..ImportReport::default()
    };

    for set in sets {
        let image_count = set_image_count(set);
        let byte_count = set_byte_count(set);
        let mut set_report = ImportSetReport {
            id: set.id.clone(),
            project: set.project.clone(),
            branch: set.branch.clone(),
            name: set.name.clone(),
            status: ImportSetStatus::WouldImport,
            story_count: set.stories.len(),
            image_count,
            byte_count,
            source: set.source.clone(),
        };

        if existing_ids.contains(set.id.as_str()) {
            set_report.status = ImportSetStatus::SkippedExisting;
            report.skipped_existing_sets += 1;
            report.sets.push(set_report);
            continue;
        }

        report.affected_images += image_count;
        report.affected_bytes += byte_count;
        if options.dry_run {
            report.would_import_sets += 1;
            set_report.status = ImportSetStatus::WouldImport;
            report.sets.push(set_report);
            continue;
        }

        if let Err(error) = upload_images(storage, set).await {
            cleanup_import_objects(storage, &set.id).await;
            return Err(error);
        }
        if let Err(error) = write_import_record(db, set).await {
            cleanup_import_objects(storage, &set.id).await;
            return Err(ImportError::new(format!(
                "failed to write screenshot set '{}' to the database after uploading images: {error}",
                set.id
            )));
        }

        report.imported_sets += 1;
        set_report.status = ImportSetStatus::Imported;
        report.sets.push(set_report);
    }

    Ok(report)
}

fn ensure_unique_set_ids(sets: &[ImportSet]) -> Result<(), ImportError> {
    let mut seen = HashSet::new();
    for set in sets {
        if !seen.insert(set.id.as_str()) {
            return Err(ImportError::new(format!(
                "screenshot set id '{}' appears more than once in the import input",
                set.id
            )));
        }
    }
    Ok(())
}

fn validate_import_set(set: &ImportSet) -> Result<(), ImportError> {
    validation::key_safe_id(&set.id, "A screenshot set id")?;
    validation::label(&set.project, "project")?;
    validation::label(&set.branch, "branch")?;
    validation::label(&set.name, "name")?;
    if set.viewport.width > i32::MAX as u32 || set.viewport.height > i32::MAX as u32 {
        return Err(ImportError::new(
            "viewport width and height must fit the database integer range",
        ));
    }
    if set.stories.len() > validation::STORIES_LIMIT {
        return Err(ImportError::new(format!(
            "a screenshot set can contain at most {} stories",
            validation::STORIES_LIMIT
        )));
    }
    validation::unique_story_ids(set.stories.iter().map(|story| story.id.as_str()))?;
    for story in &set.stories {
        validation::story_id(&story.id)?;
        validation::story_text(&story.title, "story title")?;
        validation::story_text(&story.name, "story name")?;
        match (&story.image, story.story_err) {
            (Some(bytes), _) => {
                if !has_png_signature(bytes) {
                    return Err(ImportError::new(format!(
                        "image for story '{}' in set '{}' is not a PNG",
                        story.id, set.id
                    )));
                }
                if bytes.len() as u64 > IMAGE_LIMIT_BYTES {
                    return Err(ImportError::new(format!(
                        "image for story '{}' in set '{}' exceeds the {IMAGE_LIMIT_BYTES}-byte import limit",
                        story.id, set.id
                    )));
                }
            }
            (None, false) => {
                return Err(ImportError::new(format!(
                    "normal story '{}' in set '{}' has no image",
                    story.id, set.id
                )));
            }
            (None, true) => {}
        }
    }
    Ok(())
}

async fn upload_images(storage: &ObjectStorage, set: &ImportSet) -> Result<(), ImportError> {
    let uploads = set
        .stories
        .iter()
        .filter_map(|story| story.image.clone().map(|image| (story.id.clone(), image)))
        .collect::<Vec<_>>();
    stream::iter(uploads)
        .map(|(story_id, image)| {
            let storage = storage.clone();
            let set_id = set.id.clone();
            async move {
                storage
                    .put_png(&screenshot_key(&set_id, &story_id), image)
                    .await
                    .map_err(|error| {
                        ImportError::new(format!(
                            "failed to upload image for story '{story_id}' in set '{set_id}': {error}"
                        ))
                    })
            }
        })
        .buffer_unordered(UPLOAD_CONCURRENCY)
        .try_collect::<Vec<_>>()
        .await?;
    Ok(())
}

async fn write_import_record(db: &PgPool, set: &ImportSet) -> Result<(), sqlx::Error> {
    let import = ReadyScreenshotSetImport {
        id: set.id.clone(),
        project: set.project.clone(),
        branch: set.branch.clone(),
        name: set.name.clone(),
        created_at: set.created_at,
        viewport: set.viewport.clone(),
        size_bytes: set_byte_count(set),
        stories: set
            .stories
            .iter()
            .map(|story| ReadyStoryImport {
                id: story.id.clone(),
                title: story.title.clone(),
                name: story.name.clone(),
                tags: story.tags.clone(),
                story_err: story.story_err,
                skip: story.skip,
                byte_size: story.image.as_ref().map(|image| image.len() as u64),
            })
            .collect(),
    };
    let mut transaction = db.begin().await?;
    db::screenshot_set::import_ready_in_tx(&mut transaction, &import).await?;
    transaction.commit().await
}

async fn cleanup_import_objects(storage: &ObjectStorage, set_id: &str) {
    if let Err(error) = storage.delete_prefix(&screenshot_set_prefix(set_id)).await {
        tracing::warn!(%error, set_id, "failed to clean up objects after an import error");
    }
}

fn set_image_count(set: &ImportSet) -> usize {
    set.stories
        .iter()
        .filter(|story| story.image.is_some())
        .count()
}

fn set_byte_count(set: &ImportSet) -> u64 {
    set.stories
        .iter()
        .filter_map(|story| story.image.as_ref())
        .map(|image| image.len() as u64)
        .sum()
}

fn load_directory(root: &Path, total_image_bytes: &mut u64) -> Result<Vec<ImportSet>, ImportError> {
    let mut metadata_paths = Vec::new();
    collect_metadata_paths(root, &mut metadata_paths).map_err(|error| {
        ImportError::new(format!(
            "failed to scan directory '{}': {error}",
            root.display()
        ))
    })?;
    metadata_paths.sort();
    if metadata_paths.is_empty() {
        return Err(ImportError::new(format!(
            "directory contains no metadata.json files: {}",
            root.display()
        )));
    }

    let mut sets = Vec::new();
    for metadata_path in metadata_paths {
        let metadata_file = fs::File::open(&metadata_path).map_err(|error| {
            ImportError::new(format!(
                "failed to open metadata file '{}': {error}",
                metadata_path.display()
            ))
        })?;
        let declared_size = metadata_file
            .metadata()
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let metadata_bytes = read_limited(
            metadata_file,
            declared_size,
            METADATA_LIMIT_BYTES,
            &metadata_path.display().to_string(),
            "metadata",
        )?;
        let parent = metadata_path
            .parent()
            .ok_or_else(|| ImportError::new("metadata path has no parent directory"))?;
        let mut images = BTreeMap::new();
        let entries = fs::read_dir(parent).map_err(|error| {
            ImportError::new(format!(
                "failed to read screenshot set directory '{}': {error}",
                parent.display()
            ))
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                ImportError::new(format!(
                    "failed to read an entry in '{}': {error}",
                    parent.display()
                ))
            })?;
            let file_type = entry.file_type().map_err(|error| {
                ImportError::new(format!(
                    "failed to inspect '{}': {error}",
                    entry.path().display()
                ))
            })?;
            if !file_type.is_file() {
                continue;
            }
            let file_name = entry.file_name();
            let Some(file_name) = file_name.to_str() else {
                return Err(ImportError::new(format!(
                    "file name is not valid Unicode in '{}'",
                    parent.display()
                )));
            };
            let Some(story_id) = file_name.strip_suffix(".png") else {
                continue;
            };
            let file = fs::File::open(entry.path()).map_err(|error| {
                ImportError::new(format!(
                    "failed to open image '{}': {error}",
                    entry.path().display()
                ))
            })?;
            let declared_size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
            let bytes = read_limited(
                file,
                declared_size,
                IMAGE_LIMIT_BYTES,
                &entry.path().display().to_string(),
                "image",
            )?;
            images.insert(
                story_id.to_string(),
                accept_image(
                    bytes,
                    total_image_bytes,
                    &entry.path().display().to_string(),
                )?,
            );
        }
        sets.push(build_import_set(
            &metadata_bytes,
            images,
            metadata_path.display().to_string(),
        )?);
    }
    Ok(sets)
}

fn collect_metadata_paths(path: &Path, output: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_metadata_paths(&entry.path(), output)?;
        } else if file_type.is_file() && entry.file_name() == "metadata.json" {
            output.push(entry.path());
        }
    }
    Ok(())
}

fn load_zip(path: &Path, total_image_bytes: &mut u64) -> Result<Vec<ImportSet>, ImportError> {
    let file = fs::File::open(path).map_err(|error| {
        ImportError::new(format!(
            "failed to open zip archive '{}': {error}",
            path.display()
        ))
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        ImportError::new(format!(
            "failed to read zip archive '{}': {error}",
            path.display()
        ))
    })?;
    let mut metadata_entries = BTreeMap::new();
    let mut png_entries: BTreeMap<String, Bytes> = BTreeMap::new();
    let mut entry_names = HashSet::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| {
            ImportError::new(format!(
                "failed to read zip entry {index} in '{}': {error}",
                path.display()
            ))
        })?;
        if entry.is_dir() {
            continue;
        }
        let name = normalize_zip_entry_name(entry.name()).map_err(|message| {
            ImportError::new(format!(
                "unsafe zip entry name in '{}': {message}",
                path.display()
            ))
        })?;
        if is_archive_noise(&name) {
            continue;
        }
        if !entry_names.insert(name.clone()) {
            return Err(ImportError::new(format!(
                "zip archive contains duplicate entry '{name}'"
            )));
        }
        let file_name = name.rsplit('/').next().unwrap_or(&name);
        let entry_size = entry.size();
        if file_name == "metadata.json" {
            let bytes = read_limited(
                &mut entry,
                entry_size,
                METADATA_LIMIT_BYTES,
                &name,
                "metadata",
            )?;
            metadata_entries.insert(name, bytes);
        } else if file_name.ends_with(".png") {
            let bytes = read_limited(&mut entry, entry_size, IMAGE_LIMIT_BYTES, &name, "image")?;
            png_entries.insert(name.clone(), accept_image(bytes, total_image_bytes, &name)?);
        }
    }

    if metadata_entries.is_empty() {
        return Err(ImportError::new(format!(
            "zip archive contains no metadata.json files: {}",
            path.display()
        )));
    }

    let mut sets = Vec::new();
    for (metadata_name, metadata_bytes) in metadata_entries {
        let parent = zip_parent(&metadata_name);
        let mut images = BTreeMap::new();
        for (entry_name, bytes) in &png_entries {
            if let Some(story_id) = immediate_child_png(&parent, entry_name) {
                images.insert(story_id, bytes.clone());
            }
        }
        sets.push(build_import_set(
            &metadata_bytes,
            images,
            format!("{}:{metadata_name}", path.display()),
        )?);
    }
    Ok(sets)
}

fn normalize_zip_entry_name(raw: &str) -> Result<String, String> {
    let replaced = raw.replace('\\', "/");
    let mut name = replaced.as_str();
    while let Some(rest) = name.strip_prefix("./") {
        name = rest;
    }
    if name.is_empty() || name.starts_with('/') {
        return Err(format!("'{raw}' is empty or absolute"));
    }
    if name
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!("'{raw}' contains an unsupported path component"));
    }
    Ok(name.to_string())
}

fn is_archive_noise(name: &str) -> bool {
    name.split('/').any(|part| part == "__MACOSX")
        || name
            .rsplit('/')
            .next()
            .is_some_and(|file_name| file_name.starts_with("._"))
}

fn zip_parent(metadata_name: &str) -> String {
    metadata_name
        .rsplit_once('/')
        .map(|(parent, _)| format!("{parent}/"))
        .unwrap_or_default()
}

fn immediate_child_png(parent: &str, entry_name: &str) -> Option<String> {
    let rest = entry_name.strip_prefix(parent)?;
    if rest.is_empty() || rest.contains('/') || !rest.ends_with(".png") {
        return None;
    }
    Some(rest.strip_suffix(".png")?.to_string())
}

fn build_import_set(
    metadata_bytes: &[u8],
    mut images: BTreeMap<String, Bytes>,
    source: String,
) -> Result<ImportSet, ImportError> {
    let metadata: LocalScreenshotSetMetadata =
        serde_json::from_slice(metadata_bytes).map_err(|error| {
            ImportError::new(format!("metadata at {source} is not valid JSON: {error}"))
        })?;
    let id = validation::key_safe_id(&metadata.id, "A screenshot set id")?;
    let project = validation::label(&metadata.project, "project")?;
    let branch = validation::label(&metadata.branch, "branch")?;
    let name = validation::label(&metadata.name, "name")?;
    let created_at = DateTime::parse_from_rfc3339(&metadata.created_at)
        .map_err(|error| {
            ImportError::new(format!(
                "metadata at {source} has an invalid createdAt timestamp: {error}"
            ))
        })?
        .with_timezone(&Utc);
    if metadata.viewport.width > i32::MAX as u32 || metadata.viewport.height > i32::MAX as u32 {
        return Err(ImportError::new(format!(
            "metadata at {source} has a viewport outside the database integer range"
        )));
    }
    if metadata.story_metadata_list.len() > validation::STORIES_LIMIT {
        return Err(ImportError::new(format!(
            "metadata at {source} contains more than {} stories",
            validation::STORIES_LIMIT
        )));
    }
    validation::unique_story_ids(
        metadata
            .story_metadata_list
            .iter()
            .map(|story| story.id.as_str()),
    )?;

    let mut stories = Vec::new();
    for story in metadata.story_metadata_list {
        let story_id = validation::story_id(&story.id)?;
        let title = validation::story_text(&story.title, "story title")?;
        let story_name = validation::story_text(&story.name, "story name")?;
        let image = images.remove(&story_id);
        if image.is_none() && !story.story_err {
            return Err(ImportError::new(format!(
                "metadata at {source} expects missing image '{story_id}.png' for a normal story"
            )));
        }
        stories.push(ImportStory {
            id: story_id,
            title,
            name: story_name,
            tags: story.tags,
            story_err: story.story_err,
            skip: story.skip,
            image,
        });
    }
    if let Some(extra) = images.keys().next() {
        return Err(ImportError::new(format!(
            "image '{extra}.png' at {source} is not listed in metadata.json"
        )));
    }

    Ok(ImportSet {
        id,
        project,
        branch,
        name,
        created_at,
        viewport: metadata.viewport,
        stories,
        source,
    })
}

fn read_limited(
    reader: impl Read,
    declared_size: u64,
    limit: u64,
    display: &str,
    kind: &str,
) -> Result<Vec<u8>, ImportError> {
    if declared_size > limit {
        return Err(ImportError::new(format!(
            "{kind} '{display}' exceeds the {limit}-byte import limit"
        )));
    }
    let mut bytes = Vec::new();
    let mut limited = reader.take(limit.saturating_add(1));
    limited
        .read_to_end(&mut bytes)
        .map_err(|error| ImportError::new(format!("failed to read {kind} '{display}': {error}")))?;
    if bytes.len() as u64 > limit {
        return Err(ImportError::new(format!(
            "{kind} '{display}' exceeds the {limit}-byte import limit"
        )));
    }
    Ok(bytes)
}

fn accept_image(
    bytes: Vec<u8>,
    total_image_bytes: &mut u64,
    display: &str,
) -> Result<Bytes, ImportError> {
    if !has_png_signature(&bytes) {
        return Err(ImportError::new(format!("image '{display}' is not a PNG")));
    }
    let byte_count = bytes.len() as u64;
    let new_total = total_image_bytes.checked_add(byte_count).ok_or_else(|| {
        ImportError::new("total imported image size overflowed while validating the input")
    })?;
    if new_total > TOTAL_IMAGE_LIMIT_BYTES {
        return Err(ImportError::new(format!(
            "import input exceeds the total image limit of {TOTAL_IMAGE_LIMIT_BYTES} bytes"
        )));
    }
    *total_image_bytes = new_total;
    Ok(Bytes::from(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\nnot-a-real-image-but-signed";

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "visual-test-app-import-test-{}-{name}",
            std::process::id()
        ))
    }

    fn metadata_json() -> String {
        r#"{
            "version": 1,
            "id": "set-1",
            "createdAt": "2024-06-20T17:48:36.171Z",
            "project": "project-a",
            "branch": "main",
            "name": "baseline",
            "viewport": {"width": 1920, "height": 1080},
            "size": 123,
            "storyMetadataList": [
                {"id":"story-one","title":"general/Button","name":"Main","tags":["story"],"storyErr":false},
                {"id":"story-error","title":"general/Broken","name":"Broken","tags":[],"storyErr":true}
            ]
        }"#
        .to_string()
    }

    #[test]
    fn directory_input_loads_nested_metadata_and_defaults_skip() {
        let root = temp_dir("directory");
        let set_dir = root.join("project-a/main/set-1");
        fs::create_dir_all(&set_dir).unwrap();
        fs::write(set_dir.join("metadata.json"), metadata_json()).unwrap();
        fs::write(set_dir.join("story-one.png"), PNG_BYTES).unwrap();

        let sets = load_inputs(std::slice::from_ref(&root)).unwrap();

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].id, "set-1");
        assert_eq!(sets[0].project, "project-a");
        assert_eq!(sets[0].branch, "main");
        assert_eq!(sets[0].stories.len(), 2);
        assert!(!sets[0].stories[0].skip);
        assert!(sets[0].stories[0].image.is_some());
        assert!(sets[0].stories[1].image.is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_image_for_a_normal_story_is_rejected() {
        let root = temp_dir("missing-image");
        let set_dir = root.join("project-a/main/set-1");
        fs::create_dir_all(&set_dir).unwrap();
        fs::write(set_dir.join("metadata.json"), metadata_json()).unwrap();

        let error = load_inputs(std::slice::from_ref(&root)).unwrap_err();

        assert!(error.to_string().contains("story-one.png"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn zip_input_loads_metadata_and_sibling_images() {
        let root = temp_dir("zip");
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("screenshots.zip");
        let file = fs::File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("project-a/main/set-1/metadata.json", options)
            .unwrap();
        writer.write_all(metadata_json().as_bytes()).unwrap();
        writer
            .start_file("project-a/main/set-1/story-one.png", options)
            .unwrap();
        writer.write_all(PNG_BYTES).unwrap();
        writer.finish().unwrap();

        let sets = load_inputs(&[archive_path]).unwrap();

        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].id, "set-1");
        assert!(sets[0].source.contains("metadata.json"));
        assert!(sets[0].stories[0].image.is_some());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unsafe_zip_paths_are_rejected() {
        assert!(normalize_zip_entry_name("../metadata.json").is_err());
        assert!(normalize_zip_entry_name("/absolute/metadata.json").is_err());
        assert_eq!(
            normalize_zip_entry_name("./project/metadata.json").unwrap(),
            "project/metadata.json"
        );
    }
}
