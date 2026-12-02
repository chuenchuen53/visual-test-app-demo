use std::collections::HashSet;

const NAME_LIMIT: usize = 200;
const STORY_ID_LIMIT: usize = 512;
const STORY_TEXT_LIMIT: usize = 500;
const COMMENT_LIMIT: usize = 4_000;
pub const STORIES_LIMIT: usize = 5_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationError(String);

impl ValidationError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    pub fn message(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

pub type ValidationResult<T> = Result<T, ValidationError>;

pub fn label(value: &str, field: &str) -> ValidationResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::new(format!("{field} must not be empty.")));
    }
    if trimmed.chars().count() > NAME_LIMIT {
        return Err(ValidationError::new(format!(
            "{field} must be at most {NAME_LIMIT} characters."
        )));
    }
    Ok(trimmed.to_string())
}

pub fn story_text(value: &str, field: &str) -> ValidationResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::new(format!("{field} must not be empty.")));
    }
    if trimmed.chars().count() > STORY_TEXT_LIMIT {
        return Err(ValidationError::new(format!(
            "{field} must be at most {STORY_TEXT_LIMIT} characters."
        )));
    }
    Ok(trimmed.to_string())
}

pub fn key_safe_id(value: &str, field: &str) -> ValidationResult<String> {
    if value.len() > STORY_ID_LIMIT || !valid_key_safe_id(value) {
        return Err(ValidationError::new(format!(
            "{field} must match ^[A-Za-z0-9][A-Za-z0-9_.-]*$ and be at most {STORY_ID_LIMIT} characters."
        )));
    }
    Ok(value.to_string())
}

pub fn story_id(value: &str) -> ValidationResult<String> {
    key_safe_id(value, "A story id")
}

pub fn unique_story_ids<'a>(ids: impl Iterator<Item = &'a str>) -> ValidationResult<()> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id.to_string()) {
            return Err(ValidationError::new(
                "Duplicate story ids in one screenshot set.",
            ));
        }
    }
    Ok(())
}

pub fn comment(value: &str) -> ValidationResult<String> {
    if value.chars().count() > COMMENT_LIMIT {
        return Err(ValidationError::new(format!(
            "comment must be at most {COMMENT_LIMIT} characters."
        )));
    }
    Ok(value.to_string())
}

fn valid_key_safe_id(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_id_accepts_storybook_style_ids() {
        assert!(valid_key_safe_id("components-button--primary"));
        assert!(valid_key_safe_id("a_1.2-3"));
    }

    #[test]
    fn story_id_rejects_key_unsafe_characters() {
        for value in ["", "/abc", "a/b", "a b", "-abc", ".abc", "_abc", "é"] {
            assert!(!valid_key_safe_id(value), "{value} should be invalid");
        }
    }

    #[test]
    fn labels_are_trimmed() {
        assert_eq!(
            label("  design-system  ", "project").unwrap(),
            "design-system"
        );
    }
}
