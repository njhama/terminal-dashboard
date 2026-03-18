use std::fs;
use std::path::PathBuf;

fn notes_path() -> PathBuf {
    let mut p = dirs_home();
    p.push("dashboard_notes.md");
    p
}

fn dirs_home() -> PathBuf {
    // Use APPDATA or HOME depending on platform
    if let Ok(h) = std::env::var("USERPROFILE") {
        return PathBuf::from(h);
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h);
    }
    PathBuf::from(".")
}

pub fn load() -> Vec<String> {
    let path = notes_path();
    match fs::read_to_string(&path) {
        Ok(content) => content
            .lines()
            .filter(|l| l.starts_with("- "))
            .map(|l| l.trim_start_matches("- ").to_string())
            .collect(),
        Err(_) => vec![],
    }
}

pub fn save(notes: &[String]) {
    let content = notes
        .iter()
        .map(|n| format!("- {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let _ = fs::write(notes_path(), content);
}
