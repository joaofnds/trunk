//! An HTML fragment as the pieces a word merge compares.

use super::super::tokens::{TagClass, Token, classify_tag, tag_name};
use super::strip_asset_rev;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

/// A word, a space or a tag, with the inline elements open around it.
///
/// The elements are part of what it is, so a word that only lost its bold is a
/// different unit, and a marked run can be written back with its elements balanced.
///
/// Two units compare by what they show. An asset URL names the revision that
/// rendered it, so one unchanged image is written as two different tags, and
/// comparing those would mark it as deleted and added again.
#[derive(Debug, Clone, Eq)]
pub(super) struct Unit {
    pub(super) context: Vec<String>,
    pub(super) text: String,
    shows: String,
}

impl Unit {
    fn new(context: &[String], text: &str) -> Self {
        Self {
            context: context.to_vec(),
            text: text.to_owned(),
            shows: strip_asset_rev(text),
        }
    }

    pub(super) fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    fn identity(&self) -> (&[String], &str) {
        (&self.context, &self.shows)
    }
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl Hash for Unit {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.identity().hash(state);
    }
}

impl PartialOrd for Unit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Unit {
    fn cmp(&self, other: &Self) -> Ordering {
        self.identity().cmp(&other.identity())
    }
}

/// The tokens as units. `None` when the inline tags do not nest, a fragment the
/// merge refuses rather than balances.
pub(super) fn units(tokens: &[Token]) -> Option<Vec<Unit>> {
    let mut open: Vec<String> = Vec::new();
    let mut units = Vec::new();
    for token in tokens {
        let tag = match token {
            Token::Word(text) | Token::Space(text) => {
                units.push(Unit::new(&open, text));
                continue;
            }
            Token::Tag(tag) => tag,
        };

        match classify_tag(tag) {
            TagClass::InlineOpen => open.push(tag.clone()),
            TagClass::InlineClose => {
                open.pop().filter(|last| tag_name(last) == tag_name(tag))?;
            }
            TagClass::Passthrough => units.push(Unit::new(&open, tag)),
        }
    }

    open.is_empty().then_some(units)
}
