use chrono::{DateTime, Utc};
use visual_test_app_api::{Review, StoryResponse};

#[test]
fn json_field_names_are_camel_case() {
    let story = StoryResponse {
        id: "components-button--primary".to_string(),
        title: "components/Button".to_string(),
        name: "Primary".to_string(),
        tags: vec![],
        story_err: false,
        skip: false,
        has_image: true,
        byte_size: Some(1024),
    };

    let json = serde_json::to_value(&story).unwrap();

    assert_eq!(json["storyErr"], false);
    assert_eq!(json["hasImage"], true);
    assert_eq!(json["byteSize"], 1024);
    assert!(json.get("story_err").is_none());
    assert!(json.get("has_image").is_none());
    assert!(json.get("byte_size").is_none());
}

#[test]
fn timestamps_serialize_as_rfc3339_utc() {
    let review = Review {
        rejected: false,
        comment: String::new(),
        updated_at: DateTime::parse_from_rfc3339("2026-12-01T14:10:00+00:00")
            .unwrap()
            .with_timezone(&Utc),
    };

    let json = serde_json::to_value(&review).unwrap();

    assert_eq!(json["updatedAt"], "2026-12-01T14:10:00Z");
}
