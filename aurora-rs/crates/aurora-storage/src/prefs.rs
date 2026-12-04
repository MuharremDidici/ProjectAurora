use std::path::PathBuf;
use aurora_core::ShellRuntimePreferences;
use crate::{atomic_write_bytes, aurora_data_dir, read_json_or_rotate, storage_logger};

pub struct ShellPreferencesStore {
    file_path: PathBuf,
}

impl ShellPreferencesStore {
    pub fn new(custom_path: Option<PathBuf>) -> Self {
        let file_path = custom_path.unwrap_or_else(|| aurora_data_dir().join("shell_settings.json"));
        Self { file_path }
    }

    pub fn file_path(&self) -> &PathBuf {
        &self.file_path
    }

    pub fn load(&self) -> ShellRuntimePreferences {
        let mut prefs: ShellRuntimePreferences =
            read_json_or_rotate(&self.file_path, "prefs");
        prefs.normalize();
        prefs
    }

    pub fn save(&self, prefs: &ShellRuntimePreferences) {
        let mut normalized = prefs.clone();
        normalized.normalize();
        match serde_json::to_vec_pretty(&normalized) {
            Ok(json) => {
                if let Err(err) = atomic_write_bytes(&self.file_path, &json) {
                    storage_logger().error(
                        "prefs",
                        "PREFS_SAVE_FAILED",
                        &format!("Failed to save shell_settings.json: {err}"),
                    );
                }
            }
            Err(err) => {
                storage_logger().error(
                    "prefs",
                    "PREFS_SERIALIZE_FAILED",
                    &format!("Failed to serialize shell_settings.json: {err}"),
                );
            }
        }
    }
}
