/// The bytes two texts share at their start and at their end, never part of a word.
pub(super) struct SharedEnds {
    pub(super) before: usize,
    pub(super) after: usize,
}

impl SharedEnds {
    pub(super) fn of(one: &str, other: &str) -> Self {
        let before = shared_start(one, other);

        Self {
            before,
            after: shared_end(&one[before..], &other[before..]),
        }
    }
}

fn shared_start(one: &str, other: &str) -> usize {
    let mut whole = 0;
    let mut read = 0;
    for (left, right) in one.chars().zip(other.chars()) {
        if left != right {
            break;
        }

        read += left.len_utf8();
        if !splits_a_word(one, read) && !splits_a_word(other, read) {
            whole = read;
        }
    }

    whole
}

fn shared_end(one: &str, other: &str) -> usize {
    let mut whole = 0;
    let mut read = 0;
    for (left, right) in one.chars().rev().zip(other.chars().rev()) {
        if left != right {
            break;
        }

        read += left.len_utf8();
        if !splits_a_word(one, one.len() - read) && !splits_a_word(other, other.len() - read) {
            whole = read;
        }
    }

    whole
}

fn splits_a_word(text: &str, at: usize) -> bool {
    let (before, after) = text.split_at(at);

    before.chars().next_back().is_some_and(is_of_a_word)
        && after.chars().next().is_some_and(is_of_a_word)
}

/// An accent of its own and the parts of an emoji belong to the character before them, so
/// everything past ASCII counts.
fn is_of_a_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || !character.is_ascii()
}
