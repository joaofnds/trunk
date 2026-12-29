pub(super) fn searches_for_a_conflict_in_text(source: &str) -> Vec<&str> {
    source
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
