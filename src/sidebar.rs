use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub directory: bool,
}

pub fn read_directory(path: &Path) -> Result<Vec<Entry>, String> {
    let entries =
        fs::read_dir(path).map_err(|error| format!("Не удалось открыть папку: {error}"))?;
    let mut result = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("Не удалось прочитать папку: {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "node_modules" | "target" | "dist" | "build" | "__pycache__"
            )
        {
            continue;
        }
        let directory = entry
            .file_type()
            .map_err(|error| format!("Не удалось прочитать {name}: {error}"))?
            .is_dir();
        result.push(Entry {
            path: entry.path(),
            name,
            directory,
        });
    }
    result.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(result)
}
