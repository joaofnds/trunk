//! No doc comment in this workspace carries a runnable example.
//!
//! `just cargo-test` runs nextest, which cannot run doctests, and does not
//! invoke `cargo test --doc` because its rustdoc pass costs time and runs
//! nothing. That is only safe while there is nothing to run, which is what this
//! checks.
mod fences;

use std::path::{Path, PathBuf};

use crate::commands::sources::rust_sources;
use crate::shipped_code::workspace_crate_roots;
use fences::{fences, is_runnable};

#[test]
fn no_doc_comment_carries_a_runnable_example() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources: Vec<PathBuf> = workspace_crate_roots()
        .iter()
        .flat_map(|crate_root| rust_sources(&crate_root.join("src")))
        .collect();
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
