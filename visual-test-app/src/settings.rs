use std::fs;
use std::path::PathBuf;

fn settings_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("visual-test-app")
        .join("user-setting.json")
}

pub fn read_projects_in_tab() -> Vec<String> {
    let path = settings_path();
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    value
        .get("projectsInTab")
        .and_then(|projects| projects.as_array())
        .map(|projects| {
            projects
                .iter()
                .filter_map(|project| project.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub fn write_projects_in_tab(projects: &[String]) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut value = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    value["projectsInTab"] = serde_json::json!(projects);
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_owned());
    fs::write(path, text)
}
