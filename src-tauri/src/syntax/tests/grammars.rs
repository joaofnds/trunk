use crate::syntax::FileName;

pub(super) fn grammar_of(path: &str) -> Option<&'static str> {
    FileName::of(path)
        .grammar()
        .map(|grammar| grammar.name.as_str())
}
