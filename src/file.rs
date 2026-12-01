use std::{fs, io, path::Path};

pub struct FileData {
    pub text: String,
    pub line_ending: &'static str,
}

pub fn read(path: &Path) -> Result<FileData, String> {
    let bytes = fs::read(path).map_err(|err| format!("Не удалось открыть файл: {err}"))?;
    decode(bytes)
}

fn decode(bytes: Vec<u8>) -> Result<FileData, String> {
    if bytes.contains(&0) {
        return Err("Файл содержит нулевые байты и, вероятно, является бинарным".into());
    }
    let mut text = String::from_utf8(bytes)
        .map_err(|_| "Файл содержит недопустимые данные UTF-8".to_string())?;
    let newline_count = text.bytes().filter(|byte| *byte == b'\n').count();
    let carriage_count = text.bytes().filter(|byte| *byte == b'\r').count();
    let crlf_count = text
        .as_bytes()
        .windows(2)
        .filter(|pair| *pair == b"\r\n")
        .count();
    let line_ending = if carriage_count == 0 {
        "LF"
    } else if crlf_count == newline_count && crlf_count == carriage_count {
        text = text.replace("\r\n", "\n");
        "CRLF"
    } else if newline_count == 0 {
        text = text.replace('\r', "\n");
        "CR"
    } else {
        "Mixed"
    };
    Ok(FileData { text, line_ending })
}

pub fn write(path: &Path, text: &str, line_ending: &str) -> io::Result<()> {
    match line_ending {
        "CRLF" => fs::write(path, text.replace("\r\n", "\n").replace('\n', "\r\n")),
        "CR" => fs::write(path, text.replace("\r\n", "\n").replace('\n', "\r")),
        _ => fs::write(path, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_content_and_line_endings() {
        assert_eq!(
            decode(b"one\r\ntwo\r\n".to_vec())
                .ok()
                .map(|data| data.line_ending),
            Some("CRLF")
        );
        assert_eq!(
            decode(b"hello\n".to_vec())
                .ok()
                .map(|data| data.line_ending),
            Some("LF")
        );
        assert!(decode(b"a\0b".to_vec()).is_err());
        assert!(decode(vec![0xff]).is_err());
        let crlf = decode(b"one\r\ntwo\r\n".to_vec()).expect("valid text");
        assert_eq!(crlf.text, "one\ntwo\n");
        assert_eq!(
            decode(b"one\r\ntwo\n".to_vec())
                .expect("valid text")
                .line_ending,
            "Mixed"
        );
        assert_eq!(
            decode(b"one\rtwo\r".to_vec())
                .expect("valid text")
                .line_ending,
            "CR"
        );
    }

    #[test]
    fn saves_crlf_without_changing_the_original_bytes() {
        let path = std::env::temp_dir().join(format!("gedit-lite-crlf-{}.txt", std::process::id()));
        let original = b"one\r\ntwo\r\n";
        let data = decode(original.to_vec()).expect("valid text");
        write(&path, &data.text, data.line_ending).expect("write test file");
        let written = fs::read(&path).expect("read test file");
        fs::remove_file(path).expect("remove test file");
        assert_eq!(written, original);
    }
}
