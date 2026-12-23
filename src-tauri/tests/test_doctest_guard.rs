//! No doc comment in this workspace carries a runnable example.
//!
//! `just cargo-test` runs nextest, which cannot run doctests, and does not
//! invoke `cargo test --doc` because its rustdoc pass costs time and runs
//! nothing. That is only safe while there is nothing to run, which is what this
//! checks.
use std::path::{Path, PathBuf};

/// A fenced block inside a doc comment, and the attributes on its opening fence.
struct Fence {
    file: PathBuf,
    line: usize,
    info: String,
}

/// rustdoc runs a fenced block unless its info string says otherwise. `ignore` is not
/// compiled or run at all; `text` and any other unrecognised word means "not Rust", so
/// rustdoc leaves it alone. Everything else — an empty info string, `rust`, `should_panic`,
/// `no_run`, `compile_fail` — is compiled, and all but `no_run` are executed.
fn is_runnable(info: &str) -> bool {
    let attrs: Vec<&str> = info
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .collect();

    if attrs
        .iter()
        .any(|a| *a == "ignore" || a.starts_with("ignore"))
    {
        return false;
    }
    if attrs.is_empty() {
        return true;
    }
    // Only the words rustdoc knows keep a block Rust. An unknown word (`text`, `json`,
    // `console`) marks it as another language, which rustdoc never runs.
    attrs.iter().any(|a| {
        matches!(
            *a,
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

/// Every fenced block opened inside a `///` or `//!` comment in one file.
///
/// Fences are matched only on doc-comment lines, so a fence inside ordinary code — a
/// string literal holding markdown, of which this repository has several — is never
/// seen. The opening fence's info string is what decides runnability; the closing
/// fence of a pair carries none, so fences alternate and only the odd ones are read.
fn fences(path: &Path) -> Vec<Fence> {
    let text = std::fs::read_to_string(path).expect("read a source file");
    let mut found = Vec::new();
    let mut open: Option<String> = None;

    for (i, raw) in text.lines().enumerate() {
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
        // An inline `` ``` `` inside prose is escaped in backticks and never starts a
        // line's content, so reaching here means a real fence.
        // A closing fence's info string is not an attribute list, so only an
        // opening one is recorded.
        if open.take().is_none() {
            open = Some(info.to_string());
            found.push(Fence {
                file: path.to_path_buf(),
                line: i + 1,
                info: info.trim().to_string(),
            });
        }
    }

    found
}

fn rust_sources(root: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).expect("read a source directory") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The root package and every crate directory beside it, found by their manifests, so
/// a crate added next to the others is scanned without editing this file.
fn workspace_crate_roots(manifest: &Path) -> Vec<PathBuf> {
    let mut roots = vec![manifest.to_path_buf()];
    for entry in std::fs::read_dir(manifest).expect("read the workspace directory") {
        let path = entry.expect("a directory entry").path();
        if path.join("Cargo.toml").is_file() {
            roots.push(path);
        }
    }
    roots
}

#[test]
fn no_doc_comment_carries_a_runnable_example() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = Vec::new();
    // Every crate in the workspace: a doctest in any of them is one `--doc` would
    // have run and nextest will not.
    for crate_root in workspace_crate_roots(manifest) {
        rust_sources(&crate_root.join("src"), &mut sources);
    }
    assert!(
        !sources.is_empty(),
        "found no Rust sources to scan; this guard would pass vacuously",
    );

    let runnable: Vec<String> = sources
        .iter()
        .flat_map(|path| fences(path))
        .filter(|fence| is_runnable(&fence.info))
        .map(|fence| {
            let shown = fence
                .file
                .strip_prefix(manifest)
                .unwrap_or(&fence.file)
                .display()
                .to_string();
            let info = if fence.info.is_empty() {
                "no attributes".to_string()
            } else {
                format!("```{}", fence.info)
            };
            format!("{shown}:{} ({info})", fence.line)
        })
        .collect();

    assert!(
        runnable.is_empty(),
        "a runnable doctest exists, and nothing runs it: nextest cannot, and \
         `just cargo-test` no longer invokes `cargo test --doc`. Restore the `--doc` \
         line in the justfile's `cargo-test` recipe and delete this test. Found:\n  {}",
        runnable.join("\n  "),
    );
}

#[test]
fn the_guard_recognises_which_fences_rustdoc_runs() {
    let mut fences = vec![
        "",
        "rust",
        "should_panic",
        "no_run",
        "compile_fail",
        "ignore",
        "ignore-windows",
        "text",
        "json",
        "console",
    ];

    fences.retain(|info| is_runnable(info));

    assert_eq!(
        fences,
        ["", "rust", "should_panic", "no_run", "compile_fail"]
    );
}
