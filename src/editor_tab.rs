use crate::settings::UiLanguage;
use gpui_kit::{component::input::EditorState, *};
use std::path::PathBuf;

pub struct EditorTab {
    pub id: usize,
    pub path: Option<PathBuf>,
    pub title: Option<String>,
    pub editor: Entity<EditorState>,
    pub saved: String,
    pub language: &'static str,
    pub line_ending: &'static str,
    pub saving: bool,
    pub dirty: bool,
    pub revision: u64,
    pub _subscription: Subscription,
    pub _change_subscription: Subscription,
}

impl EditorTab {
    pub fn name(&self, language: UiLanguage) -> String {
        self.title
            .clone()
            .or_else(|| {
                self.path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| language.text("Без имени", "Untitled").into())
    }
}
