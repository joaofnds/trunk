use std::path::{Path, PathBuf};

pub(super) struct Fence {
    pub(super) file: PathBuf,
    pub(super) line: usize,
    pub(super) info: String,
}

/// rustdoc runs a fenced block unless its info string says otherwise. `ignore` is not
/// compiled or run at all; `text` and any other unrecognised word means "not Rust", so
/// rustdoc leaves it alone. Everything else, which is an empty info string, `rust`,
/// `should_panic`, `no_run` or `compile_fail`, is compiled, and all but `no_run` are
/// executed.
pub(super) fn is_runnable(info: &str) -> bool {
    let attributes: Vec<&str> = info
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .collect();

    if attributes
        .iter()
        .any(|a| *a == "ignore" || a.starts_with("ignore"))
    {
        return false;
    }

    if attributes.is_empty() {
        return true;
    }

    // Only the words rustdoc knows keep a block Rust. An unknown word (`text`, `json`,
    // `console`) marks it as another language, which rustdoc never runs.
    attributes.iter().any(|attribute| {
        matches!(
            *attribute,
            "rust"
                | "should_panic"
                | "no_run"
                | "compile_fail"
                | "edition2015"
                | "edition2018"
                | "edition2021"
                | "edition2024"
        )
    })
}

pub(super) fn fences(path: &Path) -> Vec<Fence> {
    let text = std::fs::read_to_string(path).expect("read a source file");
    let mut found = Vec::new();
    let mut open: Option<String> = None;

    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim_start();
        let Some(rest) = line
            .strip_prefix("///")
            .or_else(|| line.strip_prefix("//!"))
        else {
            continue;
        };

        let rest = rest.trim_start();
        let Some(info) = rest.strip_prefix("```") else {
            continue;
        };

        if open.take().is_none() {
            open = Some(info.to_string());
            found.push(Fence {
                file: path.to_path_buf(),
                line: index + 1,
                info: info.trim().to_string(),
            });
        }
    }

    found
}
