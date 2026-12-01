use gpui_kit::{App, Bounds, Pixels, Window, WindowBounds, point, px, size};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLanguage {
    #[default]
    Ru,
    En,
}

impl UiLanguage {
    pub fn text(self, ru: &'static str, en: &'static str) -> &'static str {
        if self == Self::En { en } else { ru }
    }

    pub fn translate_error(self, error: String) -> String {
        if self == Self::Ru {
            return error;
        }
        for (ru, en) in [
            ("Не удалось открыть файл", "Could not open file"),
            (
                "Файл содержит нулевые байты и, вероятно, является бинарным",
                "The file contains null bytes and may be binary",
            ),
            (
                "Файл содержит недопустимые данные UTF-8",
                "The file contains invalid UTF-8",
            ),
            ("Не удалось открыть папку", "Could not open folder"),
            ("Не удалось прочитать папку", "Could not read folder"),
            ("Не удалось прочитать", "Could not read"),
        ] {
            if error.starts_with(ru) {
                return error.replacen(ru, en, 1);
            }
        }
        error
    }
}
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct SavedWindow {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    pub fullscreen: bool,
}

impl SavedWindow {
    pub fn capture(window: &Window) -> Self {
        let bounds = window.window_bounds();
        let rect = bounds.get_bounds();
        Self {
            x: rect.origin.x.as_f32(),
            y: rect.origin.y.as_f32(),
            width: rect.size.width.as_f32(),
            height: rect.size.height.as_f32(),
            maximized: window.is_maximized() || matches!(bounds, WindowBounds::Maximized(_)),
            fullscreen: window.is_fullscreen() || matches!(bounds, WindowBounds::Fullscreen(_)),
        }
    }

    pub fn restore(self, cx: &App) -> Option<WindowBounds> {
        if ![self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            || self.width < 600.
            || self.height < 400.
        {
            return None;
        }
        let visible = cx.displays().into_iter().find(|display| {
            let bounds = display.visible_bounds();
            self.x + self.width > bounds.origin.x.as_f32()
                && self.y + self.height > bounds.origin.y.as_f32()
                && self.x < bounds.origin.x.as_f32() + bounds.size.width.as_f32()
                && self.y < bounds.origin.y.as_f32() + bounds.size.height.as_f32()
        });
        let rect: Bounds<Pixels> = if let Some(display) = visible {
            let area = display.visible_bounds();
            let width = self.width.min(area.size.width.as_f32());
            let height = self.height.min(area.size.height.as_f32());
            let x = self.x.clamp(
                area.origin.x.as_f32(),
                area.origin.x.as_f32() + area.size.width.as_f32() - width,
            );
            let y = self.y.clamp(
                area.origin.y.as_f32(),
                area.origin.y.as_f32() + area.size.height.as_f32() - height,
            );
            Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
        } else {
            Bounds::centered(None, size(px(self.width), px(self.height)), cx)
        };
        Some(if self.fullscreen {
            WindowBounds::Fullscreen(rect)
        } else if self.maximized {
            WindowBounds::Maximized(rect)
        } else {
            WindowBounds::Windowed(rect)
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub font_size: f32,
    pub line_numbers: bool,
    pub word_wrap: bool,
    pub sidebar: bool,
    pub welcome: bool,
    pub dark: Option<bool>,
    pub recent: Vec<PathBuf>,
    pub last_folder: Option<PathBuf>,
    pub window: Option<SavedWindow>,
    pub language: UiLanguage,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_size: 14.,
            line_numbers: true,
            word_wrap: false,
            sidebar: false,
            welcome: true,
            dark: None,
            recent: Vec::new(),
            last_folder: None,
            window: None,
            language: UiLanguage::Ru,
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| {
            std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config").into_os_string())
        })?;
    Some(PathBuf::from(base).join("gedit-lite"))
}

fn path() -> Option<PathBuf> {
    Some(data_dir()?.join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("Не удалось определить папку настроек")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, data).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_defaults_to_russian_and_round_trips() {
        let old: Settings = serde_json::from_str("{}").expect("legacy settings");
        assert_eq!(old.language, UiLanguage::Ru);
        let mut selected = old;
        selected.language = UiLanguage::En;
        let saved = serde_json::to_string(&selected).expect("serialize settings");
        let restored: Settings = serde_json::from_str(&saved).expect("deserialize settings");
        assert_eq!(restored.language, UiLanguage::En);
    }
}
