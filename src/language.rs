use std::path::Path;

// Names are GPUI Kit's built-in language identifiers.
const EXTENSIONS: &[(&str, &str)] = &[
    ("rs", "rust"),
    ("go", "go"),
    ("py", "python"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("ts", "typescript"),
    ("tsx", "tsx"),
    ("jsx", "javascript"),
    ("json", "json"),
    ("toml", "toml"),
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("html", "html"),
    ("css", "css"),
    ("c", "c"),
    ("h", "c"),
    ("cpp", "cpp"),
    ("hpp", "cpp"),
    ("cs", "csharp"),
    ("java", "java"),
    ("kt", "kotlin"),
    ("lua", "lua"),
    ("rb", "ruby"),
    ("php", "php"),
    ("sh", "bash"),
    ("bash", "bash"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("sql", "sql"),
    ("zig", "zig"),
    ("swift", "swift"),
    ("scala", "scala"),
    ("diff", "diff"),
    ("graphql", "graphql"),
    ("proto", "proto"),
    ("svelte", "svelte"),
    ("astro", "astro"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("cmake", "cmake"),
    ("ejs", "ejs"),
    ("erb", "erb"),
];

pub fn detect(path: &Path, content: &str) -> Option<&'static str> {
    if let Some(extension) = path.extension().and_then(|s| s.to_str())
        && let Some((_, language)) = EXTENSIONS
            .iter()
            .find(|(ext, _)| ext.eq_ignore_ascii_case(extension))
    {
        return Some(language);
    }
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    match name.to_ascii_lowercase().as_str() {
        "makefile" | "gnumakefile" => return Some("make"),
        "cargo.lock" => return Some("toml"),
        ".bashrc" | ".bash_profile" | ".profile" => return Some("bash"),
        _ => {}
    }
    let first = content.lines().next().unwrap_or("");
    if first.starts_with("#!") {
        let interpreter = first.to_ascii_lowercase();
        for (needle, language) in [
            ("python", "python"),
            ("bash", "bash"),
            ("/sh", "bash"),
            ("node", "javascript"),
            ("ruby", "ruby"),
        ] {
            if interpreter.contains(needle) {
                return Some(language);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_extension_filename_shebang_and_plain_text() {
        assert_eq!(detect(Path::new("test.RS"), ""), Some("rust"));
        assert_eq!(detect(Path::new("Cargo.lock"), ""), Some("toml"));
        assert_eq!(detect(Path::new("Makefile"), ""), Some("make"));
        assert_eq!(
            detect(Path::new("script"), "#!/usr/bin/env python3\n"),
            Some("python")
        );
        assert_eq!(detect(Path::new("settings.conf"), "hello"), None);
    }
}
