use crate::{atomic_write_bytes, aurora_data_dir, read_json_or_rotate, storage_logger};
use aurora_core::ShellRuntimePreferences;
use std::path::PathBuf;

pub struct ShellPreferencesStore {
    file_path: PathBuf,
}

impl ShellPreferencesStore {
    pub fn new(custom_path: Option<PathBuf>) -> Self {
        let file_path =
            custom_path.unwrap_or_else(|| aurora_data_dir().join("shell_settings.json"));
        Self { file_path }
    }

    pub fn file_path(&self) -> &PathBuf {
        &self.file_path
    }

    pub fn load(&self) -> ShellRuntimePreferences {
        let mut prefs: ShellRuntimePreferences = read_json_or_rotate(&self.file_path, "prefs");
        let healed_city = crate::heal_turkish_mojibake(&prefs.weather_city);
        if healed_city != prefs.weather_city {
            prefs.weather_city = healed_city;
        }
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

#[cfg(test)]
// Test-only assertions may unwrap setup I/O per AGENTS.md §2.1.
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn load_heals_turkish_mojibake_in_weather_city() {
        let tmp =
            std::env::temp_dir().join(format!("aurora_prefs_mojibake_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("shell_settings.json");

        std::fs::write(&path, r#"{"weatherCity":"Ä°stanbul"}"#).unwrap();
        let store = ShellPreferencesStore::new(Some(path.clone()));
        assert_eq!(store.load().weather_city, "İstanbul");

        std::fs::write(&path, r#"{"weatherCity":"Ã‡anakkale / Ã–demiÅŸ / AÄŸrÄ±"}"#).unwrap();
        assert_eq!(store.load().weather_city, "Çanakkale / Ödemiş / Ağrı");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
