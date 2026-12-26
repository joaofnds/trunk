use std::fmt::Write as _;

use git2::FileMode;

#[derive(Clone)]
pub(super) struct File {
    pub(super) path: String,
    pub(super) contents: String,
    pub(super) mode: FileMode,
}

pub(super) fn file(path: impl Into<String>, contents: impl Into<String>) -> File {
    File {
        path: path.into(),
        contents: contents.into(),
        mode: FileMode::Blob,
    }
}

pub(super) fn link(path: &str, target: &str) -> File {
    File {
        mode: FileMode::Link,
        ..file(path, target)
    }
}

pub(super) fn text(seed: &str) -> String {
    (1..=20).fold(String::new(), |mut text, line| {
        writeln!(text, "{seed} {line}").unwrap();
        text
    })
}

pub(super) fn directory(dir: &str, count: usize) -> Vec<File> {
    (0..count)
        .map(|place| file(format!("{dir}/f{place:03}"), text(&place.to_string())))
        .collect()
}

pub(super) fn edited(files: Vec<File>) -> Vec<File> {
    files
        .into_iter()
        .map(|file| File {
            contents: format!("{}edited\n", file.contents),
            ..file
        })
        .collect()
}
