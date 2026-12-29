use std::path::Path;

use super::abbreviations::Abbreviations;
use super::declared::{DeclaredName, Life, declared_in};
use crate::shipped_code::workspace_sources;

/// The lines a one-letter name may live, as `i` does in a short loop.
const SHORT_LIFE: usize = 3;

/// What a place is called, on a screen and in a grid.
const PLACE: [&str; 2] = ["x", "y"];

/// The standard library's names for a conversion to text and from it.
const CONVERSIONS: [&str; 2] = ["as_str", "from_str"];

pub(super) fn unclear_in_the_workspace() -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let abbreviations = Abbreviations::read();

    workspace_sources()
        .into_iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(&file).unwrap();
            let shown = file.strip_prefix(manifest).unwrap().display().to_string();

            unclear_in(&source, &abbreviations)
                .into_iter()
                .map(move |unclear| format!("{shown}:{}: {}", unclear.line, unclear.why))
        })
        .collect()
}

pub(super) struct Unclear {
    pub(super) line: usize,
    pub(super) why: String,
}

pub(super) fn unclear_in(source: &str, abbreviations: &Abbreviations) -> Vec<Unclear> {
    declared_in(source)
        .into_iter()
        .filter_map(|declared| {
            why_unclear(&declared, abbreviations).map(|why| Unclear {
                line: declared.line,
                why,
            })
        })
        .collect()
}

fn why_unclear(declared: &DeclaredName, abbreviations: &Abbreviations) -> Option<String> {
    let name = declared.name.as_str();
    if CONVERSIONS.contains(&name) {
        return None;
    }

    let short = name.to_lowercase().split('_').find_map(|word| {
        abbreviations
            .whole_word_for(word)
            .map(|whole| format!("{name}, write {whole} for {word}"))
    });

    short.or_else(|| {
        let is_short_lived = matches!(declared.life, Life::Lines(lines) if lines <= SHORT_LIFE);
        let outlives = name.len() == 1 && !is_short_lived && !PLACE.contains(&name);

        outlives.then(|| format!("{name}, lives longer than {SHORT_LIFE} lines"))
    })
}
