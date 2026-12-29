use std::collections::HashMap;
use std::path::Path;

/// The short words no name may hold, shared with the guard of the TypeScript code.
pub(super) struct Abbreviations {
    whole_words: HashMap<String, String>,
}

impl Abbreviations {
    pub(super) fn read() -> Self {
        let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/abbreviations.json");
        let written = std::fs::read(list).expect("the repository lists its abbreviations");

        Self {
            whole_words: serde_json::from_slice(&written).expect("the list names a word for each"),
        }
    }

    pub(super) fn whole_word_for(&self, word: &str) -> Option<&str> {
        self.whole_words.get(word).map(String::as_str)
    }
}
