mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bytes::Bytes;
use chrono::Utc;
use common::{
    app_state, infrastructure, offline_app_state, png, solid_png, supabase_config, unique_name,
};
use serde_json::Value;
use tower::ServiceExt;
use visual_test_app_server::db::screenshot_set::{ReadyScreenshotSetImport, ReadyStoryImport};
use visual_test_app_server::http::router;
use visual_test_app_server::import::{ImportOptions, ImportSet, ImportStory, import_sets};

async fn response_json(response: axum::response::Response) -> (StatusCode, Value) {
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap()
    };
    (status, json)
}

#[tokio::test]
async fn framework_errors_use_the_error_json_shape_without_infrastructure() {
    let app = router(offline_app_state());

    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, json) = response_json(health).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "ok");

    let missing = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/missing")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, json) = response_json(missing).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(json["error"].is_string());

    let method = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, json) = response_json(method).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(json["error"].is_string());
}

#[tokio::test]
async fn validation_errors_happen_before_any_infrastructure_call() {
    let app = router(offline_app_state());

    let invalid_json = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/comparisons")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("not json"))
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, json) = response_json(invalid_json).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json["error"].is_string());

    let empty_name = serde_json::json!({
        "name": "  ",
        "refSetId": "reference",
        "testSetId": "test"
    });
    let invalid_field = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/comparisons")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(empty_name.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let (status, json) = response_json(invalid_field).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(json["error"].is_string());
}

#[tokio::test]
async fn screenshot_set_upload_routes_are_not_public_without_infrastructure() {
    let app = router(offline_app_state());

    for (method, path, expected) in [
        ("POST", "/screenshot-sets", StatusCode::NOT_FOUND),
        ("POST", "/screenshot-sets/set/ready", StatusCode::NOT_FOUND),
        (
            "PUT",
            "/screenshot-sets/set/images/story",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let (status, json) = response_json(response).await;
        assert_eq!(status, expected, "{method} {path}: {json}");
        assert!(json["error"].is_string());
    }
}

#[tokio::test]
async fn json_body_limits_map_to_413_without_infrastructure() {
    let app = router(offline_app_state());
    let large_body = " ".repeat(1024 * 1024 + 1);
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/comparisons")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(large_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let (status, json) = response_json(response).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(json["error"].is_string());
}

#[tokio::test]
async fn storage_put_get_and_prefix_delete_work_when_s3_is_configured() {
    let Some(config) = supabase_config() else {
        eprintln!("skipping storage integration test: S3 configuration is absent");
        return;
    };
    let storage = visual_test_app_server::storage::ObjectStorage::new(&config);
    let prefix = format!("integration-test/{}/", uuid::Uuid::new_v4().simple());
    let first_key = format!("{prefix}first.png");
    let second_key = format!("{prefix}nested/second.png");
    let bytes = Bytes::from(solid_png(4, 4, [10, 20, 30, 255]));

    storage.put_png(&first_key, bytes.clone()).await.unwrap();
    storage.put_png(&second_key, bytes.clone()).await.unwrap();
    assert_eq!(storage.get(&first_key).await.unwrap(), Some(bytes.clone()));
    assert_eq!(storage.get(&second_key).await.unwrap(), Some(bytes));

    storage.delete_prefix(&prefix).await.unwrap();
    assert_eq!(storage.get(&first_key).await.unwrap(), None);
    assert_eq!(storage.get(&second_key).await.unwrap(), None);
}

fn ready_db_import(
    project: &str,
    name: &str,
    stories: Vec<(&str, u64)>,
) -> ReadyScreenshotSetImport {
    ReadyScreenshotSetImport {
        id: uuid::Uuid::new_v4().to_string(),
        project: project.to_string(),
        branch: "main".to_string(),
        name: name.to_string(),
        created_at: Utc::now(),
        viewport: visual_test_app_api::Viewport {
            width: 100,
            height: 100,
        },
        size_bytes: stories.iter().map(|(_, byte_size)| byte_size).sum(),
        stories: stories
            .into_iter()
            .map(|(id, byte_size)| ReadyStoryImport {
                id: id.to_string(),
                title: format!("integration/{id}"),
                name: id.replace('-', " "),
                tags: vec![],
                story_err: false,
                skip: false,
                byte_size: Some(byte_size),
            })
            .collect(),
    }
}

#[tokio::test]
async fn database_rules_hold_when_database_url_is_configured() {
    let Some(db) = common::database().await else {
        eprintln!("skipping database integration test: DATABASE_URL is absent");
        return;
    };
    let project = unique_name("db-rules");
    let first = ready_db_import(
        &project,
        "baseline",
        vec![("common", 128), ("removed", 256)],
    );
    let second = ready_db_import(&project, "candidate", vec![("common", 128), ("added", 256)]);
    let first_set = first.id.clone();
    let second_set = second.id.clone();

    let mut transaction = db.begin().await.unwrap();
    visual_test_app_server::db::screenshot_set::import_ready_in_tx(&mut transaction, &first)
        .await
        .unwrap();
    visual_test_app_server::db::screenshot_set::import_ready_in_tx(&mut transaction, &second)
        .await
        .unwrap();
    transaction.commit().await.unwrap();

    let project_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects WHERE name = $1")
        .bind(&project)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(project_count, 1);
    let branch_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM branches b JOIN projects p ON p.id = b.project_id WHERE p.name = $1",
    )
    .bind(&project)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(branch_count, 1);

    let summary = visual_test_app_server::db::screenshot_set::summary(&db, &first_set)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(summary.size_bytes, 384);
    assert_eq!(summary.status, "ready");

    let reference_set = visual_test_app_server::db::comparison::source_set(&db, &first_set)
        .await
        .unwrap()
        .unwrap();
    let test_set = visual_test_app_server::db::comparison::source_set(&db, &second_set)
        .await
        .unwrap()
        .unwrap();
    let reference_stories =
        visual_test_app_server::db::screenshot_set::list_stories(&db, &first_set)
            .await
            .unwrap();
    let test_stories = visual_test_app_server::db::screenshot_set::list_stories(&db, &second_set)
        .await
        .unwrap();
    let mut transaction = db.begin().await.unwrap();
    let comparison_id = visual_test_app_server::db::comparison::create_in_tx(
        &mut transaction,
        "candidate against baseline",
        &reference_set,
        &test_set,
        &reference_stories,
        &test_stories,
    )
    .await
    .unwrap();
    transaction.commit().await.unwrap();

    let item_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM comparison_items WHERE comparison_id = $1")
            .bind(&comparison_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(item_count, 3);

    let mut transaction = db.begin().await.unwrap();
    visual_test_app_server::db::screenshot_set::delete_in_tx(&mut transaction, &first_set)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let comparison_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM comparisons WHERE id = $1")
            .bind(&comparison_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(comparison_count, 1);

    let mut transaction = db.begin().await.unwrap();
    assert!(
        visual_test_app_server::db::comparison::delete_in_tx(&mut transaction, &comparison_id)
            .await
            .unwrap()
    );
    transaction.commit().await.unwrap();
    let item_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM comparison_items WHERE comparison_id = $1")
            .bind(&comparison_id)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(item_count, 0);

    let mut transaction = db.begin().await.unwrap();
    visual_test_app_server::db::screenshot_set::delete_in_tx(&mut transaction, &second_set)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let remaining_project_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM projects WHERE name = $1")
            .bind(&project)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(remaining_project_count, 0);
}

async fn send_json(
    app: &Router,
    method: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut builder = Request::builder().method(method).uri(path);
    let body = if let Some(body) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(body.to_string())
    } else {
        Body::empty()
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    response_json(response).await
}

fn import_story(id: &str, skip: bool, image: Vec<u8>) -> ImportStory {
    ImportStory {
        id: id.to_string(),
        title: format!("integration/{id}"),
        name: id.replace('-', " "),
        tags: vec![],
        story_err: false,
        skip,
        image: Some(Bytes::from(image)),
    }
}

fn import_set(project: &str, name: &str, stories: Vec<ImportStory>) -> ImportSet {
    ImportSet {
        id: uuid::Uuid::new_v4().to_string(),
        project: project.to_string(),
        branch: "main".to_string(),
        name: name.to_string(),
        created_at: Utc::now(),
        viewport: visual_test_app_api::Viewport {
            width: 320,
            height: 200,
        },
        stories,
        source: "integration test".to_string(),
    }
}

#[tokio::test]
async fn http_status_contract_and_comparison_workflow_when_infrastructure_is_configured() {
    let Some(infrastructure) = infrastructure().await else {
        eprintln!("skipping HTTP integration test: DATABASE_URL or S3 configuration is absent");
        return;
    };
    let state = app_state(
        infrastructure.db.clone(),
        infrastructure.storage.clone(),
        true,
    );
    let app = router(state);
    let project = unique_name("http-contract");

    let same_png = solid_png(16, 16, [30, 60, 90, 255]);
    let reference_diff_png = png(16, 16, [20, 60, 90, 255]);
    let test_diff_png = png(16, 16, [180, 60, 90, 255]);
    let skip_reference_png = solid_png(16, 16, [1, 2, 3, 255]);
    let skip_test_png = solid_png(16, 16, [200, 2, 3, 255]);
    let extra_png = solid_png(16, 16, [120, 20, 20, 255]);

    let reference = import_set(
        &project,
        "baseline",
        vec![
            import_story("same-story", false, same_png.clone()),
            import_story("diff-story", false, reference_diff_png),
            import_story("removed-story", false, extra_png.clone()),
            import_story("skip-story", true, skip_reference_png),
        ],
    );
    let test = import_set(
        &project,
        "candidate",
        vec![
            import_story("same-story", false, same_png.clone()),
            import_story("diff-story", false, test_diff_png),
            import_story("added-story", false, extra_png),
            import_story("skip-story", true, skip_test_png),
        ],
    );
    let reference_set = reference.id.clone();
    let test_set = test.id.clone();
    let report = import_sets(
        &infrastructure.db,
        &infrastructure.storage,
        &[reference, test],
        ImportOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(report.imported_sets, 2);
    assert_eq!(report.skipped_existing_sets, 0);

    for (method, path, expected) in [
        ("POST", "/screenshot-sets", StatusCode::NOT_FOUND),
        (
            "POST",
            &format!("/screenshot-sets/{reference_set}/ready"),
            StatusCode::NOT_FOUND,
        ),
        (
            "PUT",
            &format!("/screenshot-sets/{reference_set}/images/same-story"),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
    ] {
        let (status, json) = send_json(&app, method, path, Some(serde_json::json!({}))).await;
        assert_eq!(status, expected, "{method} {path}: {json}");
    }

    let detail_path = format!("/screenshot-sets/{reference_set}");
    let (status, body) = send_json(&app, "GET", &detail_path, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["status"], "ready");
    assert!(
        body["stories"]
            .as_array()
            .unwrap()
            .iter()
            .all(|story| story["hasImage"] == true && story["byteSize"].is_number())
    );

    let image_path = format!("/screenshot-sets/{reference_set}/images/same-story");
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&image_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "private, max-age=31536000, immutable"
    );

    let same_pair = serde_json::json!({
        "name": "self comparison",
        "refSetId": reference_set,
        "testSetId": reference_set,
    });
    let (status, _) = send_json(&app, "POST", "/comparisons", Some(same_pair)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let create_comparison = serde_json::json!({
        "name": "candidate against baseline",
        "refSetId": reference_set,
        "testSetId": test_set,
    });
    let (status, body) = send_json(&app, "POST", "/comparisons", Some(create_comparison)).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["status"], "queued");
    assert!(body.get("items").is_none());
    let comparison_id = body["id"].as_str().unwrap().to_string();

    let comparison_path = format!("/comparisons/{comparison_id}");
    let mut detail = serde_json::Value::Null;
    for _ in 0..60 {
        let (status, body) = send_json(&app, "GET", &comparison_path, None).await;
        assert_eq!(status, StatusCode::OK);
        if body["status"] == "ready" {
            detail = body;
            break;
        }
        if body["status"] == "failed" {
            panic!("comparison failed: {body}");
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(detail["status"], "ready");
    let items = detail["items"].as_array().unwrap();
    assert_eq!(items.len(), 5);
    let kind_by_id: std::collections::HashMap<_, _> = items
        .iter()
        .map(|item| {
            (
                item["storyId"].as_str().unwrap(),
                item["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(kind_by_id["same-story"], "same");
    assert_eq!(kind_by_id["diff-story"], "diff");
    assert_eq!(kind_by_id["added-story"], "added");
    assert_eq!(kind_by_id["removed-story"], "removed");
    assert_eq!(kind_by_id["skip-story"], "skip");

    let diff_path = format!("/comparisons/{comparison_id}/diff-images/diff-story");
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&diff_path)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );
    let same_diff_path = format!("/comparisons/{comparison_id}/diff-images/same-story");
    let (status, _) = send_json(&app, "GET", &same_diff_path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let same_review_path = format!("/comparisons/{comparison_id}/reviews/same-story");
    let review = serde_json::json!({ "rejected": true, "comment": "not reviewable" });
    let (status, _) = send_json(&app, "PUT", &same_review_path, Some(review)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let diff_review_path = format!("/comparisons/{comparison_id}/reviews/diff-story");
    let review = serde_json::json!({ "rejected": true, "comment": "padding regressed" });
    let (status, body) = send_json(&app, "PUT", &diff_review_path, Some(review)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["rejected"], true);
    assert_eq!(body["comment"], "padding regressed");
    assert!(body["updatedAt"].is_string());

    let (status, body) = send_json(&app, "GET", "/catalog", None).await;
    assert_eq!(status, StatusCode::OK);
    let comparison = body["comparisons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|comparison| comparison["id"] == comparison_id)
        .unwrap();
    assert_eq!(comparison["counts"]["same"], 1);
    assert_eq!(comparison["counts"]["diff"], 1);
    assert_eq!(comparison["counts"]["added"], 1);
    assert_eq!(comparison["counts"]["removed"], 1);
    assert_eq!(comparison["counts"]["skip"], 1);
    assert_eq!(comparison["review"]["reviewable"], 3);
    assert_eq!(comparison["review"]["reviewed"], 1);
    assert_eq!(comparison["review"]["rejected"], 1);

    let (status, _) = send_json(&app, "DELETE", &diff_review_path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send_json(&app, "DELETE", &diff_review_path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send_json(&app, "DELETE", &comparison_path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send_json(&app, "DELETE", &comparison_path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for set_id in [reference_set, test_set] {
        let path = format!("/screenshot-sets/{set_id}");
        let (status, _) = send_json(&app, "DELETE", &path, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let (status, body) = send_json(&app, "GET", "/catalog", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !body["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["name"] == project)
    );
}
