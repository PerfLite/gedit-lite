use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};

use gpui_kit::{
    component::{
        Sizable as _, WindowExt as _,
        button::ButtonVariant,
        button::{Button, ButtonVariants as _},
        dialog::AlertDialog,
        input::{Editor, EditorState, InputEvent},
        menu::{DropdownMenu as _, PopupMenuItem},
        resizable::{h_resizable, resizable_panel},
        text::TextView,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::{
    editor_tab::EditorTab,
    file, language,
    recovery::{self, RecoveredTab, Snapshot},
    settings::{Settings, UiLanguage},
    sidebar::{self, Entry},
    theme,
};

actions!(
    gedit_lite,
    [
        OpenFile,
        SaveFile,
        SaveFileAs,
        NewFile,
        CloseTab,
        ToggleSidebar,
        ToggleZen,
        TogglePreview,
        ZoomIn,
        ZoomOut
    ]
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Editor,
    Split,
    Preview,
}

fn welcome_text(language: UiLanguage) -> &'static str {
    language.text(
        "# QuickText\n\nДобро пожаловать в быстрый текстовый редактор.\n\n## Горячие клавиши\n\n- Ctrl+O — открыть файл\n- Ctrl+S — сохранить\n- Ctrl+F — поиск\n- Ctrl+B — проводник\n- F11 — Zen-режим\n",
        "# QuickText\n\nWelcome to a fast text editor.\n\n## Keyboard shortcuts\n\n- Ctrl+O — open file\n- Ctrl+S — save\n- Ctrl+F — search\n- Ctrl+B — file explorer\n- F11 — Zen mode\n",
    )
}

pub struct EditorApp {
    tabs: Vec<EditorTab>,
    active: usize,
    next_id: usize,
    error: Option<String>,
    dark: bool,
    settings: Settings,
    folder: Option<PathBuf>,
    directories: HashMap<PathBuf, Vec<Entry>>,
    expanded: HashSet<PathBuf>,
    view_mode: ViewMode,
    zen: bool,
    preview_cache: Option<(usize, u64, SharedString)>,
    recovery_generation: u64,
    allow_close: bool,
    automatic_tab: Option<usize>,
}

impl EditorApp {
    fn set_language(&mut self, language: UiLanguage, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.language = language;
        for tab in &mut self.tabs {
            if matches!(tab.title.as_deref(), Some("Добро пожаловать" | "Welcome")) {
                tab.title = Some(language.text("Добро пожаловать", "Welcome").into());
                if !tab.dirty && tab.path.is_none() {
                    let text = welcome_text(language);
                    tab.editor
                        .update(cx, |editor, cx| editor.set_value(text, window, cx));
                    tab.saved = text.into();
                    tab.revision = tab.revision.wrapping_add(1);
                }
            } else if let Some(title) = tab.title.as_mut()
                && let Some(name) = title
                    .strip_prefix("Восстановлено — ")
                    .or_else(|| title.strip_prefix("Recovered — "))
                    .map(str::to_owned)
            {
                let name = if matches!(name.as_str(), "без имени" | "untitled") {
                    language.text("без имени", "untitled").to_string()
                } else {
                    name
                };
                *title = format!(
                    "{}{}",
                    language.text("Восстановлено — ", "Recovered — "),
                    name
                );
            }
        }
        self.persist_settings();
        cx.notify();
    }

    fn zoom(&mut self, amount: f32, cx: &mut Context<Self>) {
        let size = (self.settings.font_size + amount).clamp(8., 36.);
        if size != self.settings.font_size {
            self.settings.font_size = size;
            self.persist_settings();
            cx.notify();
        }
    }

    fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(1., cx);
    }

    fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(-1., cx);
    }

    fn persist_recovery(&mut self, cx: &App) {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        let tabs = self
            .tabs
            .iter()
            .filter(|tab| tab.dirty)
            .map(|tab| RecoveredTab {
                path: tab.path.clone(),
                text: tab.editor.read(cx).value().to_string(),
                saved: tab.saved.clone(),
                line_ending: tab.line_ending.into(),
            })
            .collect();
        if let Err(error) = recovery::save(&Snapshot {
            generation: self.recovery_generation,
            tabs,
        }) {
            self.error = Some(format!(
                "{}: {error}",
                self.settings.language.text(
                    "Не удалось сохранить восстановление",
                    "Could not save recovery data"
                )
            ));
        }
    }

    fn discard_recovery(&mut self) {
        self.recovery_generation = self.recovery_generation.wrapping_add(1);
        if let Err(error) = recovery::save(&Snapshot {
            generation: self.recovery_generation,
            tabs: Vec::new(),
        }) {
            self.error = Some(format!(
                "{}: {error}",
                self.settings.language.text(
                    "Не удалось очистить восстановление",
                    "Could not clear recovery data"
                )
            ));
        }
    }

    fn schedule_recovery(&mut self, cx: &mut Context<Self>) {
        let version = self.tabs.iter().map(|tab| tab.revision).sum::<u64>();
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let _ = view.update(cx, |this, cx| {
                if this.tabs.iter().map(|tab| tab.revision).sum::<u64>() == version {
                    this.persist_recovery(cx);
                }
            });
        })
        .detach();
    }

    #[cfg(windows)]
    pub fn start_ipc(
        &mut self,
        receiver: std::sync::mpsc::Receiver<crate::ipc::OpenRequest>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                while let Ok(request) = receiver.try_recv() {
                    if view
                        .update_in(cx, |this, window, cx| {
                            window.activate_window();
                            if let Some(path) = request.path {
                                this.open_path(path, window, cx);
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                }
            }
        })
        .detach();
    }

    pub fn capture_window(&mut self, window: &Window) {
        self.settings.window = Some(crate::settings::SavedWindow::capture(window));
        self.persist_settings();
    }

    fn persist_settings(&mut self) {
        if let Err(error) = self.settings.save() {
            self.error = Some(format!(
                "{}: {error}",
                self.settings
                    .language
                    .text("Не удалось сохранить настройки", "Could not save settings")
            ));
        }
    }

    fn new_file(&mut self, _: &NewFile, window: &mut Window, cx: &mut Context<Self>) {
        self.add_tab(None, String::new(), "text", "LF", window, cx);
        self.discard_automatic_tab(cx);
    }

    fn discard_automatic_tab(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.automatic_tab.take() else {
            return;
        };
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let tab = &self.tabs[index];
        if tab.path.is_none() && !tab.dirty && tab.editor.read(cx).value().as_ref() == tab.saved {
            self.tabs.remove(index);
            if index < self.active {
                self.active -= 1;
            }
            cx.notify();
        }
    }

    fn close_active_tab(&mut self, _: &CloseTab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get(self.active) {
            self.close_tab(tab.id, window, cx);
        }
    }

    fn toggle_sidebar(&mut self, _: &ToggleSidebar, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.sidebar = !self.settings.sidebar;
        if self.settings.sidebar
            && let Some(folder) = self.folder.clone()
            && !self.directories.contains_key(&folder)
        {
            self.load_directory(folder, window, cx);
        }
        self.persist_settings();
        cx.notify();
    }

    fn toggle_zen(&mut self, _: &ToggleZen, _: &mut Window, cx: &mut Context<Self>) {
        self.zen = !self.zen;
        cx.notify();
    }

    fn toggle_preview(&mut self, _: &TogglePreview, _: &mut Window, cx: &mut Context<Self>) {
        if self
            .tabs
            .get(self.active)
            .is_none_or(|tab| tab.language != "markdown")
        {
            return;
        }
        self.view_mode = if self.view_mode == ViewMode::Editor {
            ViewMode::Split
        } else {
            ViewMode::Editor
        };
        cx.notify();
    }

    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(
                self.settings
                    .language
                    .text("Открыть папку", "Open folder")
                    .into(),
            ),
        });
        cx.spawn_in(window, async move |view, window| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = view.update_in(window, |this, window, cx| {
                        this.folder = Some(path.clone());
                        this.settings.last_folder = Some(path.clone());
                        this.directories.clear();
                        this.expanded.clear();
                        this.settings.sidebar = true;
                        this.persist_settings();
                        this.load_directory(path, window, cx);
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings
                            .language
                            .text("Не удалось выбрать папку", "Could not choose folder")
                    ));
                    cx.notify();
                });
            }
            Err(error) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings.language.text(
                            "Диалог выбора папки прерван",
                            "Folder dialog was interrupted"
                        )
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn load_directory(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let task_path = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { sidebar::read_directory(&task_path) });
        cx.spawn_in(window, async move |view, window| {
            let result = task.await;
            let _ = view.update_in(window, |this, _, cx| {
                match result {
                    Ok(entries) => {
                        this.directories.insert(path, entries);
                    }
                    Err(error) => this.error = Some(this.settings.language.translate_error(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_folder(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.expanded.remove(&path) {
            self.expanded.insert(path.clone());
            if !self.directories.contains_key(&path) {
                self.load_directory(path, window, cx);
            }
        }
        cx.notify();
    }

    fn visible_entries(&self, path: &PathBuf, depth: usize, out: &mut Vec<(usize, Entry)>) {
        if let Some(entries) = self.directories.get(path) {
            for entry in entries {
                out.push((depth, entry.clone()));
                if entry.directory && self.expanded.contains(&entry.path) {
                    self.visible_entries(&entry.path, depth + 1, out);
                }
            }
        }
    }

    fn remember_file(&mut self, path: PathBuf) {
        self.settings.recent.retain(|entry| entry != &path);
        self.settings.recent.insert(0, path);
        self.settings.recent.truncate(10);
        self.persist_settings();
    }

    fn set_line_numbers(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.line_numbers = value;
        for tab in &self.tabs {
            tab.editor
                .update(cx, |editor, cx| editor.set_line_number(value, window, cx));
        }
        self.persist_settings();
        cx.notify();
    }

    fn set_wrap(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.word_wrap = value;
        for tab in &self.tabs {
            tab.editor
                .update(cx, |editor, cx| editor.set_soft_wrap(value, window, cx));
        }
        self.persist_settings();
        cx.notify();
    }

    pub fn confirm_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.allow_close {
            return true;
        }
        self.capture_window(window);
        if self.tabs.iter().any(|tab| tab.saving) {
            self.error = Some(
                self.settings
                    .language
                    .text(
                        "Дождитесь завершения сохранения",
                        "Wait for saving to finish",
                    )
                    .into(),
            );
            cx.notify();
            return false;
        }
        if !self
            .tabs
            .iter()
            .any(|tab| tab.dirty && tab.editor.read(cx).value().as_ref() != tab.saved)
        {
            self.discard_recovery();
            return true;
        }
        if window.has_active_dialog(cx) {
            return false;
        }
        self.persist_recovery(cx);
        let view = cx.entity().downgrade();
        let language = self.settings.language;
        window.open_alert_dialog(cx, move |dialog: AlertDialog, _, _| {
            let view = view.clone();
            dialog
                .confirm()
                .centered()
                .title(language.text("Закрыть редактор?", "Close the editor?"))
                .description(language.text(
                    "Несохранённые изменения будут потеряны.",
                    "Unsaved changes will be lost.",
                ))
                .ok_text(language.text("Закрыть", "Close"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(language.text("Отмена", "Cancel"))
                .on_ok(move |_, window, cx| {
                    let _ = view.update(cx, |this, _| {
                        this.discard_recovery();
                        this.allow_close = true;
                    });
                    window.defer(cx, |window, _| window.remove_window());
                    true
                })
        });
        false
    }

    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let recovered = recovery::load();
        let mut settings = Settings::load();
        settings.font_size = settings.font_size.clamp(8., 36.);
        let dark = settings.dark.unwrap_or(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        theme::set_dark(dark, cx);
        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            error: None,
            dark,
            settings,
            folder: None,
            directories: HashMap::new(),
            expanded: HashSet::new(),
            view_mode: ViewMode::Editor,
            zen: false,
            preview_cache: None,
            recovery_generation: recovered.generation,
            allow_close: false,
            automatic_tab: None,
        };
        let welcome = app.settings.welcome && recovered.tabs.is_empty();
        let ui_language = app.settings.language;
        let text = if welcome {
            welcome_text(ui_language)
        } else {
            ""
        };
        if recovered.tabs.is_empty() {
            app.add_tab(
                None,
                text.into(),
                if welcome { "markdown" } else { "text" },
                "LF",
                window,
                cx,
            );
            if welcome {
                app.tabs[0].title = Some(ui_language.text("Добро пожаловать", "Welcome").into());
            }
            app.automatic_tab = Some(app.tabs[0].id);
        } else {
            for entry in recovered.tabs {
                let language = entry
                    .path
                    .as_ref()
                    .and_then(|path| language::detect(path, &entry.text))
                    .unwrap_or("text");
                let ending = if entry.line_ending == "CRLF" {
                    "CRLF"
                } else {
                    "LF"
                };
                app.add_tab(None, entry.text, language, ending, window, cx);
                let tab = app.tabs.last_mut().expect("just added");
                tab.title = Some(format!(
                    "{}{}",
                    ui_language.text("Восстановлено — ", "Recovered — "),
                    entry
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| ui_language.text("без имени", "untitled").into())
                ));
                tab.saved = entry.saved;
                tab.dirty = true;
            }
        }
        if let Some(folder) = app.settings.last_folder.clone() {
            app.folder = Some(folder.clone());
            if app.settings.sidebar {
                app.load_directory(folder, window, cx);
            }
        }
        if let Some(path) = path {
            app.open_path(path, window, cx);
        }
        app
    }

    fn add_tab(
        &mut self,
        path: Option<PathBuf>,
        text: String,
        language: &'static str,
        line_ending: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(language)
                .line_number(self.settings.line_numbers)
                .soft_wrap(self.settings.word_wrap)
                .default_value(text.clone())
        });
        let id = self.next_id;
        self.next_id += 1;
        let subscription = cx.observe(&editor, |_, _, cx| cx.notify());
        let change_subscription =
            cx.subscribe(&editor, move |this, editor, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.id == id) {
                        let state = editor.read(cx);
                        let text = state.text();
                        let saved = tab.saved.as_bytes();
                        let mut offset = 0;
                        tab.dirty = text.len() != saved.len()
                            || text.chunks().any(|chunk| {
                                let bytes = chunk.as_bytes();
                                let end = offset + bytes.len();
                                let different = saved.get(offset..end) != Some(bytes);
                                offset = end;
                                different
                            });
                        tab.revision = tab.revision.wrapping_add(1);
                    }
                    this.schedule_recovery(cx);
                    cx.notify();
                }
            });
        self.tabs.push(EditorTab {
            id,
            path,
            title: None,
            editor: editor.clone(),
            saved: text,
            language,
            line_ending,
            saving: false,
            dirty: false,
            revision: 0,
            _subscription: subscription,
            _change_subscription: change_subscription,
        });
        self.active = self.tabs.len() - 1;
        editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let path = path.canonicalize().unwrap_or(path);
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.path.as_ref() == Some(&path))
        {
            self.active = index;
            self.tabs[index].editor.focus_handle(cx).focus(window, cx);
            cx.notify();
            return;
        }
        let task_path = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { file::read(&task_path) });
        cx.spawn_in(window, async move |view, window| {
            let result = task.await;
            let _ = view.update_in(window, |this, window, cx| match result {
                Ok(data) => {
                    let lang = language::detect(&path, &data.text).unwrap_or("text");
                    this.remember_file(path.clone());
                    this.add_tab(Some(path), data.text, lang, data.line_ending, window, cx);
                    this.discard_automatic_tab(cx);
                }
                Err(error) => {
                    this.error = Some(this.settings.language.translate_error(error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn choose_file(&mut self, _: &OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(
                self.settings
                    .language
                    .text("Открыть файл", "Open file")
                    .into(),
            ),
        });
        cx.spawn_in(window, async move |view, window| match receiver.await {
            Ok(Ok(Some(paths))) => {
                let _ = view.update_in(window, |this, window, cx| {
                    for path in paths {
                        this.open_path(path, window, cx);
                    }
                });
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings
                            .language
                            .text("Не удалось открыть диалог", "Could not open dialog")
                    ));
                    cx.notify();
                });
            }
            Err(error) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings
                            .language
                            .text("Диалог открытия прерван", "Open dialog was interrupted")
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save(&mut self, _: &SaveFile, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((id, path)) = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.path.clone().map(|path| (tab.id, path)))
        {
            self.write_path(id, path, window, cx);
        } else {
            self.save_as(&SaveFileAs, window, cx);
        }
    }

    fn save_as(&mut self, _: &SaveFileAs, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.id) else {
            return;
        };
        let directory = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.path.as_ref())
            .and_then(|path| path.parent())
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let receiver = cx.prompt_for_new_path(&directory, None);
        cx.spawn_in(window, async move |view, window| match receiver.await {
            Ok(Ok(Some(path))) => {
                let _ = view.update_in(window, |this, window, cx| {
                    this.write_path(id, path, window, cx)
                });
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings
                            .language
                            .text("Не удалось открыть диалог", "Could not open dialog")
                    ));
                    cx.notify();
                });
            }
            Err(error) => {
                let _ = view.update_in(window, |this, _, cx| {
                    this.error = Some(format!(
                        "{}: {error}",
                        this.settings
                            .language
                            .text("Диалог сохранения прерван", "Save dialog was interrupted")
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn write_path(
        &mut self,
        id: usize,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.saving {
            return;
        }
        tab.saving = true;
        let revision = tab.revision;
        let line_ending = tab.line_ending;
        let text = tab.editor.read(cx).value().to_string();
        let data = text.clone();
        let target = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { file::write(&target, &data, line_ending) });
        cx.spawn_in(window, async move |view, window| {
            let result = task.await;
            let _ = view.update_in(window, |this, _, cx| {
                if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.saving = false;
                }
                match result {
                    Ok(()) => {
                        let recent_path = path.clone();
                        if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.id == id) {
                            let language = language::detect(&path, &text).unwrap_or("text");
                            tab.language = language;
                            tab.editor
                                .update(cx, |editor, cx| editor.set_highlighter(language, cx));
                            tab.path = Some(path);
                            tab.title = None;
                            tab.saved = text;
                            tab.dirty = tab.revision != revision;
                        }
                        this.remember_file(recent_path);
                        this.persist_recovery(cx);
                    }
                    Err(error) => {
                        this.error = Some(format!(
                            "{}: {error}",
                            this.settings
                                .language
                                .text("Не удалось сохранить файл", "Could not save file")
                        ))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn close_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        if tab.saving {
            self.error = Some(
                self.settings
                    .language
                    .text(
                        "Дождитесь завершения сохранения",
                        "Wait for saving to finish",
                    )
                    .into(),
            );
            cx.notify();
            return;
        }
        if tab.dirty && tab.editor.read(cx).value().as_ref() != tab.saved {
            if window.has_active_dialog(cx) {
                return;
            }
            let view = cx.entity().downgrade();
            let language = self.settings.language;
            window.open_alert_dialog(cx, move |dialog: AlertDialog, _, _| {
                let view = view.clone();
                dialog
                    .confirm()
                    .centered()
                    .title(language.text("Закрыть несохранённый файл?", "Close the unsaved file?"))
                    .description(
                        language.text("Изменения будут потеряны.", "Changes will be lost."),
                    )
                    .ok_text(language.text("Закрыть", "Close"))
                    .ok_variant(ButtonVariant::Danger)
                    .cancel_text(language.text("Отмена", "Cancel"))
                    .on_ok(move |_, window, cx| {
                        let _ = view.update(cx, |this, cx| this.remove_tab(id, window, cx));
                        true
                    })
            });
        } else {
            self.remove_tab(id, window, cx);
        }
    }

    fn remove_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.automatic_tab == Some(id) {
            self.automatic_tab = None;
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.tabs.remove(index);
            if index < self.active {
                self.active -= 1;
            }
            self.active = self.active.min(self.tabs.len().saturating_sub(1));
        }
        if self.tabs.is_empty() {
            self.add_tab(None, String::new(), "text", "LF", window, cx);
            self.automatic_tab = self.tabs.last().map(|tab| tab.id);
        } else {
            self.tabs[self.active]
                .editor
                .focus_handle(cx)
                .focus(window, cx);
        }
        self.persist_recovery(cx);
        cx.notify();
    }
}

impl Render for EditorApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chrome = if self.dark { 0x141416 } else { 0xf4f4f5 };
        let surface = if self.dark { 0x18181b } else { 0xffffff };
        let border = if self.dark { 0x27272a } else { 0xd4d4d8 };
        let muted = if self.dark { 0xa1a1aa } else { 0x52525b };
        let ui = self.settings.language;
        let view = cx.entity();
        let recent = self.settings.recent.clone();
        let menu_view = view.clone();
        let menu = Button::new("main-menu")
            .ghost()
            .small()
            .label("☰")
            .dropdown_menu(move |mut menu, window, _| {
                menu = menu
                    .item(
                        PopupMenuItem::new(ui.text("Новый файл  Ctrl+N", "New file  Ctrl+N"))
                            .on_click(window.listener_for(&menu_view, |this, _, window, cx| {
                                this.new_file(&NewFile, window, cx)
                            })),
                    )
                    .item(
                        PopupMenuItem::new(ui.text("Открыть файл  Ctrl+O", "Open file  Ctrl+O"))
                            .on_click(window.listener_for(&menu_view, |this, _, window, cx| {
                                this.choose_file(&OpenFile, window, cx)
                            })),
                    )
                    .item(
                        PopupMenuItem::new(ui.text("Сохранить  Ctrl+S", "Save  Ctrl+S")).on_click(
                            window.listener_for(&menu_view, |this, _, window, cx| {
                                this.save(&SaveFile, window, cx)
                            }),
                        ),
                    )
                    .item(
                        PopupMenuItem::new(
                            ui.text("Сохранить как…  Ctrl+Shift+S", "Save as…  Ctrl+Shift+S"),
                        )
                        .on_click(
                            window.listener_for(&menu_view, |this, _, window, cx| {
                                this.save_as(&SaveFileAs, window, cx)
                            }),
                        ),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ui.text("Открыть папку", "Open folder")).on_click(
                            window.listener_for(&menu_view, |this, _, window, cx| {
                                this.choose_folder(window, cx)
                            }),
                        ),
                    );
                if !recent.is_empty() {
                    menu = menu
                        .separator()
                        .label(ui.text("Недавние файлы", "Recent files"));
                    for path in &recent {
                        let path = path.clone();
                        let label = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        menu = menu.item(PopupMenuItem::new(label).on_click(
                            window.listener_for(&menu_view, move |this, _, window, cx| {
                                this.open_path(path.clone(), window, cx)
                            }),
                        ));
                    }
                    menu = menu.item(
                        PopupMenuItem::new(ui.text("Очистить список", "Clear list")).on_click(
                            window.listener_for(&menu_view, |this, _, _, cx| {
                                this.settings.recent.clear();
                                this.persist_settings();
                                cx.notify();
                            }),
                        ),
                    );
                }
                menu
            });

        let settings_view = view.clone();
        let font_size = self.settings.font_size;
        let lines = self.settings.line_numbers;
        let wrap = self.settings.word_wrap;
        let welcome = self.settings.welcome;
        let dark = self.dark;
        let settings = Button::new("settings")
            .ghost()
            .small()
            .label("⚙")
            .dropdown_menu(move |menu, window, _| {
                menu.label(ui.text("НАСТРОЙКИ", "SETTINGS"))
                    .item(
                        PopupMenuItem::new(format!(
                            "{}: {:.0}   −",
                            ui.text("Размер шрифта", "Font size"),
                            font_size
                        ))
                        .on_click(window.listener_for(
                            &settings_view,
                            |this, _, _, cx| {
                                this.settings.font_size = (this.settings.font_size - 1.).max(8.);
                                this.persist_settings();
                                cx.notify();
                            },
                        )),
                    )
                    .item(
                        PopupMenuItem::new(ui.text("Увеличить шрифт  +", "Increase font size  +"))
                            .on_click(window.listener_for(&settings_view, |this, _, _, cx| {
                                this.settings.font_size = (this.settings.font_size + 1.).min(36.);
                                this.persist_settings();
                                cx.notify();
                            })),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ui.text("Номера строк", "Line numbers"))
                            .checked(lines)
                            .on_click(window.listener_for(
                                &settings_view,
                                move |this, _, window, cx| {
                                    this.set_line_numbers(!lines, window, cx)
                                },
                            )),
                    )
                    .item(
                        PopupMenuItem::new(ui.text("Перенос строк", "Word wrap"))
                            .checked(wrap)
                            .on_click(
                                window.listener_for(&settings_view, move |this, _, window, cx| {
                                    this.set_wrap(!wrap, window, cx)
                                }),
                            ),
                    )
                    .item(
                        PopupMenuItem::new(
                            ui.text("Приветствие при запуске", "Welcome on startup"),
                        )
                        .checked(welcome)
                        .on_click(window.listener_for(
                            &settings_view,
                            move |this, _, _, cx| {
                                this.settings.welcome = !welcome;
                                this.persist_settings();
                                cx.notify();
                            },
                        )),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ui.text("Тёмная тема", "Dark theme"))
                            .checked(dark)
                            .on_click(window.listener_for(&settings_view, |this, _, _, cx| {
                                this.dark = true;
                                this.settings.dark = Some(true);
                                theme::set_dark(true, cx);
                                this.persist_settings();
                                cx.notify();
                            })),
                    )
                    .item(
                        PopupMenuItem::new(ui.text("Светлая тема", "Light theme"))
                            .checked(!dark)
                            .on_click(window.listener_for(&settings_view, |this, _, _, cx| {
                                this.dark = false;
                                this.settings.dark = Some(false);
                                theme::set_dark(false, cx);
                                this.persist_settings();
                                cx.notify();
                            })),
                    )
                    .separator()
                    .label(ui.text("ЯЗЫК", "LANGUAGE"))
                    .item(
                        PopupMenuItem::new(ui.text("Русский", "Russian"))
                            .checked(ui == UiLanguage::Ru)
                            .on_click(
                                window.listener_for(&settings_view, |this, _, window, cx| {
                                    this.set_language(UiLanguage::Ru, window, cx)
                                }),
                            ),
                    )
                    .item(
                        PopupMenuItem::new("English")
                            .checked(ui == UiLanguage::En)
                            .on_click(
                                window.listener_for(&settings_view, |this, _, window, cx| {
                                    this.set_language(UiLanguage::En, window, cx)
                                }),
                            ),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ui.text("Zen-режим  F11", "Zen mode  F11")).on_click(
                            window.listener_for(&settings_view, |this, _, window, cx| {
                                this.toggle_zen(&ToggleZen, window, cx)
                            }),
                        ),
                    )
            });

        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let id = tab.id;
                let label = format!("{}{}", tab.name(ui), if tab.dirty { " ●" } else { "" });
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(32.))
                    .bg(rgb(if index == self.active {
                        surface
                    } else {
                        chrome
                    }))
                    .border_t_2()
                    .border_color(rgb(if index == self.active {
                        0x3b82f6
                    } else {
                        chrome
                    }))
                    .child(
                        Button::new(SharedString::from(format!("tab-{id}")))
                            .ghost()
                            .small()
                            .label(label)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.active = index;
                                this.tabs[index].editor.focus_handle(cx).focus(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("close-{id}")))
                            .ghost()
                            .small()
                            .label("×")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.close_tab(id, window, cx)
                            })),
                    )
            })
            .collect::<Vec<_>>();

        let tab = &self.tabs[self.active];
        let markdown = tab.language == "markdown";
        let editor = tab.editor.clone();
        let tab_id = tab.id;
        let revision = tab.revision;
        let position = tab.editor.read(cx).cursor_position();
        let status = format!(
            "{}  ·  {}  ·  {}:{}  ·  UTF-8  ·  {}",
            tab.name(ui),
            tab.language,
            position.line + 1,
            position.character + 1,
            tab.line_ending
        );
        let show_preview = markdown && !self.zen && self.view_mode != ViewMode::Editor;
        let show_editor = !show_preview || self.view_mode == ViewMode::Split;
        if show_preview
            && self
                .preview_cache
                .as_ref()
                .is_none_or(|(id, rev, _)| *id != tab_id || *rev != revision)
        {
            self.preview_cache = Some((tab_id, revision, editor.read(cx).value()));
        }
        let preview = self
            .preview_cache
            .as_ref()
            .map(|(_, _, text)| text.clone())
            .unwrap_or_default();

        let mut header = div()
            .h(px(36.))
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .bg(rgb(chrome))
            .border_b_1()
            .border_color(rgb(border))
            .child(menu)
            .child(
                Button::new("toggle-sidebar")
                    .ghost()
                    .small()
                    .label("☷")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_sidebar(&ToggleSidebar, window, cx)
                    })),
            )
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .children(tabs),
            );
        if markdown {
            for (mode, label) in [
                (ViewMode::Editor, "✎"),
                (ViewMode::Split, "◫"),
                (ViewMode::Preview, "◉"),
            ] {
                let selected = self.view_mode == mode;
                header = header.child(
                    Button::new(SharedString::from(format!("view-{label}")))
                        .small()
                        .label(label)
                        .when(selected, |button| button.primary())
                        .when(!selected, |button| button.ghost())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.view_mode = mode;
                            if mode != ViewMode::Preview {
                                let editor = this.tabs[this.active].editor.clone();
                                window.defer(cx, move |window, cx| {
                                    editor.focus_handle(cx).focus(window, cx);
                                });
                            }
                            cx.notify();
                        })),
                );
            }
        }
        header = header.child(settings);

        let mut entries = Vec::new();
        if let Some(folder) = &self.folder {
            self.visible_entries(folder, 0, &mut entries);
        }
        let items = entries
            .into_iter()
            .map(|(depth, entry)| {
                let path = entry.path.clone();
                let expanded = self.expanded.contains(&path);
                let icon = if entry.directory {
                    if expanded { "▾" } else { "▸" }
                } else {
                    "·"
                };
                let label = format!("{}{} {}", "  ".repeat(depth.min(12)), icon, entry.name);
                let is_dir = entry.directory;
                Button::new(SharedString::from(format!("tree-{}", path.display())))
                    .ghost()
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if is_dir {
                            this.toggle_folder(path.clone(), window, cx);
                        } else {
                            this.open_path(path.clone(), window, cx);
                        }
                    }))
            })
            .collect::<Vec<_>>();
        let folder_name = self
            .folder
            .as_ref()
            .map(|p| {
                p.file_name()
                    .unwrap_or(p.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            })
            .unwrap_or_else(|| ui.text("ПРОВОДНИК", "EXPLORER").into());
        let sidebar = div()
            .w(px(220.))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(chrome))
            .border_r_1()
            .border_color(rgb(border))
            .child(
                div()
                    .h(px(32.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(rgb(muted)).child(folder_name))
                    .child(
                        Button::new("open-folder")
                            .ghost()
                            .small()
                            .label(ui.text("Открыть", "Open"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.choose_folder(window, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("folder-tree")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .px_1()
                    .when(self.folder.is_none(), |view| {
                        view.child(div().p_3().text_xs().text_color(rgb(muted)).child(
                            ui.text("Откройте папку через меню", "Open a folder from the menu"),
                        ))
                    })
                    .children(items),
            );
        let mut content = div().flex().flex_1().min_h_0().w_full();
        if self.settings.sidebar && !self.zen {
            content = content.child(sidebar);
        }
        let zoom_view = view.clone();
        let wheel_capture = canvas(
            |bounds, _, _| bounds,
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && event.control
                        && bounds.contains(&event.position)
                    {
                        let delta = match event.delta {
                            ScrollDelta::Lines(point) => point.y,
                            ScrollDelta::Pixels(point) => point.y.as_f32() / 40.,
                        };
                        if delta.abs() >= 0.1 {
                            zoom_view.update(cx, |this, cx| {
                                this.zoom(if delta > 0. { 1. } else { -1. }, cx)
                            });
                            cx.stop_propagation();
                        }
                    }
                });
            },
        )
        .absolute()
        .size_full();
        let editor_pane = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .bg(rgb(surface))
            .child(wheel_capture)
            .child(
                Editor::new(&editor)
                    .bordered(false)
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(font_size)),
            );
        let preview_pane = div()
            .id("markdown-preview")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .bg(rgb(chrome))
            .border_l_1()
            .border_color(rgb(border))
            .p_6()
            .child(TextView::markdown(
                SharedString::from(format!("preview-{tab_id}")),
                preview,
            ));
        if show_editor && show_preview {
            content = content.child(
                div().flex_1().min_w_0().h_full().child(
                    h_resizable("markdown-split")
                        .child(
                            resizable_panel()
                                .size(px(320.))
                                .size_range(px(180.)..Pixels::MAX)
                                .child(editor_pane),
                        )
                        .child(preview_pane.into_any_element()),
                ),
            );
        } else if show_editor {
            content = content.child(editor_pane);
        } else if show_preview {
            content = content.child(preview_pane);
        }
        div()
            .id("editor-app")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(surface))
            .on_action(cx.listener(Self::choose_file))
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::save_as))
            .on_action(cx.listener(Self::new_file))
            .on_action(cx.listener(Self::close_active_tab))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::toggle_zen))
            .on_action(cx.listener(Self::toggle_preview))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                if event.control {
                    let delta = match event.delta {
                        ScrollDelta::Lines(point) => point.y,
                        ScrollDelta::Pixels(point) => point.y.as_f32() / 40.,
                    };
                    if delta.abs() >= 0.1 {
                        this.zoom(if delta > 0. { 1. } else { -1. }, cx);
                        cx.stop_propagation();
                    }
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                for path in paths.0.iter().cloned() {
                    this.open_path(path, window, cx);
                }
            }))
            .when(!self.zen, |view| view.child(header))
            .when_some(self.error.clone(), |view, error| {
                view.child(div().px_3().text_color(rgb(0xe55353)).child(error))
            })
            .child(content)
            .when(!self.zen, |view| {
                view.child(
                    div()
                        .h(px(24.))
                        .px_3()
                        .flex()
                        .items_center()
                        .text_xs()
                        .text_color(rgb(muted))
                        .bg(rgb(chrome))
                        .border_t_1()
                        .border_color(rgb(border))
                        .child(status),
                )
            })
    }
}
