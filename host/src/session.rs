//! Session persistence: which plugins were loaded, saved as a JSON list of
//! paths in `plugins.session.json` next to the executable. The host reloads
//! them at startup so plugins and their windows survive a restart.

use std::path::{Path, PathBuf};

pub fn session_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("plugins.session.json")))
        .unwrap_or_else(|| PathBuf::from("plugins.session.json"))
}

/// Reads the saved plugin paths. Missing or broken file: empty list.
pub fn load(path: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    match serde_json::from_str::<Vec<PathBuf>>(&text) {
        Ok(paths) => paths,
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "Plugin session file is invalid, ignoring it");
            Vec::new()
        }
    }
}

/// Reads the saved plugin paths from the default location.
pub fn load_default() -> Vec<PathBuf> {
    load(&session_path())
}

/// Saves the plugin paths.
pub fn save(path: &Path, paths: &[PathBuf]) {
    match serde_json::to_string_pretty(paths) {
        Ok(text) => {
            if let Err(e) = std::fs::write(path, text) {
                tracing::warn!(path = %path.display(), error = %e, "Could not save the plugin session");
            }
        }
        Err(e) => tracing::warn!(error = %e, "Could not serialise the plugin session"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_paths_round_trip() {
        let path = std::env::temp_dir().join("chart_session_test.json");
        let paths = vec![PathBuf::from("plugins/a.dll"), PathBuf::from("plugins/b.py")];
        save(&path, &paths);
        assert_eq!(load(&path), paths);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_or_broken_file_gives_empty_list() {
        let path = std::env::temp_dir().join("chart_session_test_missing.json");
        let _ = std::fs::remove_file(&path);
        assert!(load(&path).is_empty());
        std::fs::write(&path, "not json").unwrap();
        assert!(load(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
