fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        if let Err(error) = winres::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
        {
            panic!("Не удалось добавить значок приложения: {error}");
        }
    }
}
