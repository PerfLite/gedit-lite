use gpui_kit::{
    App,
    component::{Theme, ThemeMode},
};

pub fn set_dark(dark: bool, cx: &mut App) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
}
