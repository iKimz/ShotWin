use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    #[serde(deserialize_with = "capture_shortcuts")]
    pub shortcuts: [usize; 3],
    pub repeat: usize,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            shortcuts: [3, 4, 5],
            repeat: 7,
            language: String::new(),
        }
    }
}

fn capture_shortcuts<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<[usize; 3], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Current([usize; 3]),
        WithScrolling([usize; 4]),
    }
    Ok(match Stored::deserialize(deserializer)? {
        Stored::Current(keys) => keys,
        Stored::WithScrolling([screen, region, window, _]) => [screen, region, window],
    })
}

fn file() -> io::Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
    Ok(PathBuf::from(root).join("Shotwin").join("settings.json"))
}

impl Settings {
    pub fn keys(&self) -> [usize; 4] {
        let [screen, region, window] = self.shortcuts;
        [screen, region, window, self.repeat]
    }

    pub fn load() -> io::Result<Self> {
        let bytes = match std::fs::read(file()?) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let settings: Self = serde_json::from_slice(&bytes)?;
        if settings.version != 1 || settings.keys().iter().any(|&index| index >= 22) {
            return Err(io::Error::other(
                "Unsupported Shotwin settings. Existing settings were preserved.",
            ));
        }
        Ok(settings)
    }

    pub fn save(&self) -> io::Result<()> {
        let path = file()?;
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Settings folder unavailable."))?;
        std::fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(temp.as_file_mut(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_capture_shortcuts_when_loading_legacy_scrolling_settings() {
        let settings: Settings =
            serde_json::from_str(r#"{"version":1,"shortcuts":[18,4,20,6],"language":"th"}"#)
                .unwrap();
        assert_eq!(settings.shortcuts, [18, 4, 20]);
        assert_eq!(settings.language, "th");
        assert_eq!(
            serde_json::to_value(settings).unwrap()["shortcuts"],
            serde_json::json!([18, 4, 20])
        );
    }

    #[test]
    fn missing_shortcuts_keep_three_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"version":1}"#).unwrap();
        assert_eq!(settings.shortcuts, [3, 4, 5]);
    }
}
