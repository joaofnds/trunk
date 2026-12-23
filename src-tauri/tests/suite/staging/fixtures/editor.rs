#[cfg(target_os = "macos")]
pub fn open_draft(path: &std::path::Path, content: &str) -> std::fs::File {
    std::fs::write(path, content).unwrap();
    std::fs::OpenOptions::new().append(true).open(path).unwrap()
}

#[cfg(target_os = "macos")]
pub fn save_again(mut editor: std::fs::File) {
    use std::io::Write;
    editor.write_all(b"later\n").unwrap();
}
