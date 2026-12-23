use crate::commands::sources;
use std::path::Path;

/// The lines before a source's tests that search a text for the words git reports a
/// conflict in.
fn searches_for_a_conflict_in_text(source: &str) -> Vec<&str> {
    let production = source.split("#[cfg(test)]").next().unwrap();
    production
        .lines()
        .filter(|line| {
            let line = line.to_lowercase();
            let searches = line.contains("contains(\"") || line.contains("includes(\"");
            searches
                && ["conflict", "could not apply", "automatic merge failed"]
                    .iter()
                    .any(|words| line.contains(words))
        })
        .collect()
}

#[test]
fn a_search_for_a_conflict_in_text_is_found() {
    let source = r#"
        let paused = stderr.to_lowercase().contains("conflict");
        let status = status.contains(Status::CONFLICTED);
        if (msg.includes("could not apply")) {
    "#;

    assert_eq!(searches_for_a_conflict_in_text(source).len(), 2);
}

#[test]
fn no_source_learns_of_a_conflict_from_gits_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = sources::rust_sources(&root.join("src"));
    files.extend(sources::rust_sources(&root.join("git/src")));
    files.retain(|file| !file.ends_with("tests.rs"));
    files.push(root.join("../src/components/staging/StagingPanel.svelte"));

    let searching: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(file).unwrap();
            searches_for_a_conflict_in_text(&source)
                .into_iter()
                .map(|line| format!("{}: {}", file.display(), line.trim()))
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(
        searching,
        Vec::<String>::new(),
        "read trunk_git::conflict_stop instead"
    );
}
