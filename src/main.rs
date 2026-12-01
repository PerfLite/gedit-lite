#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod editor_tab;
mod file;
#[cfg(windows)]
mod ipc;
mod language;
mod recovery;
mod settings;
mod sidebar;
mod theme;

use app::{
    CloseTab, EditorApp, NewFile, OpenFile, SaveFile, SaveFileAs, TogglePreview, ToggleSidebar,
    ToggleZen, ZoomIn, ZoomOut,
};
use gpui_kit::{component::Root, *};

fn main() {
    let initial_path = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    #[cfg(windows)]
    let Some(mut instance) = (match ipc::acquire(initial_path.clone()) {
        Ok(instance) => instance,
        Err(error) => {
            eprintln!("Не удалось подключиться к редактору: {error}");
            return;
        }
    }) else {
        return;
    };
    #[cfg(windows)]
    let receiver = instance.receiver.take().expect("primary receiver");
    let saved_window = settings::Settings::load().window;
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.bind_keys([
                KeyBinding::new("ctrl-o", OpenFile, None),
                KeyBinding::new("ctrl-s", SaveFile, None),
                KeyBinding::new("ctrl-shift-s", SaveFileAs, None),
                KeyBinding::new("cmd-o", OpenFile, None),
                KeyBinding::new("cmd-s", SaveFile, None),
                KeyBinding::new("cmd-shift-s", SaveFileAs, None),
                KeyBinding::new("ctrl-n", NewFile, None),
                KeyBinding::new("cmd-n", NewFile, None),
                KeyBinding::new("ctrl-w", CloseTab, None),
                KeyBinding::new("cmd-w", CloseTab, None),
                KeyBinding::new("ctrl-b", ToggleSidebar, None),
                KeyBinding::new("cmd-b", ToggleSidebar, None),
                KeyBinding::new("ctrl-p", TogglePreview, None),
                KeyBinding::new("cmd-p", TogglePreview, None),
                KeyBinding::new("f11", ToggleZen, None),
                KeyBinding::new("ctrl-+", ZoomIn, None),
                KeyBinding::new("ctrl-=", ZoomIn, None),
                KeyBinding::new("ctrl--", ZoomOut, None),
                KeyBinding::new("cmd-+", ZoomIn, None),
                KeyBinding::new("cmd-=", ZoomIn, None),
                KeyBinding::new("cmd--", ZoomOut, None),
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
            let options = WindowOptions {
                window_bounds: Some(
                    saved_window
                        .and_then(|saved| saved.restore(cx))
                        .unwrap_or_else(|| WindowBounds::centered(size(px(900.), px(600.)), cx)),
                ),
                window_min_size: Some(size(px(600.), px(400.))),
                ..Default::default()
            };
            if let Err(error) = cx.open_window(options, |window, cx| {
                window.set_window_title("gedit-lite");
                let view = cx.new(|cx| EditorApp::new(initial_path, window, cx));
                #[cfg(windows)]
                view.update(cx, |app, cx| app.start_ipc(receiver, window, cx));
                let weak_view = view.downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    weak_view
                        .update(cx, |app, cx| app.confirm_window_close(window, cx))
                        .unwrap_or(true)
                });
                cx.new(|cx| Root::new(view, window, cx))
            }) {
                eprintln!("Не удалось открыть окно: {error}");
                cx.quit();
            }
        });
}
