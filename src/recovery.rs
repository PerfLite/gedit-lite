use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings;

#[derive(Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub generation: u64,
    pub tabs: Vec<RecoveredTab>,
}

#[derive(Serialize, Deserialize)]
pub struct RecoveredTab {
    pub path: Option<PathBuf>,
    pub text: String,
    pub saved: String,
    pub line_ending: String,
}

fn slot(index: u64) -> Option<PathBuf> {
    Some(settings::data_dir()?.join(format!("recovery-{}.json", index % 2)))
}

pub fn load() -> Snapshot {
    (0..2)
        .filter_map(|index| {
            let data = fs::read(slot(index)?).ok()?;
            serde_json::from_slice::<Snapshot>(&data).ok()
        })
        .max_by_key(|snapshot| snapshot.generation)
        .unwrap_or_default()
}

pub fn save(snapshot: &Snapshot) -> Result<(), String> {
    let path = slot(snapshot.generation).ok_or("Не удалось определить папку восстановления")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let data = serde_json::to_vec(snapshot).map_err(|error| error.to_string())?;
    fs::write(path, data).map_err(|error| error.to_string())
}
