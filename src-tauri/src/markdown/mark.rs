/// The side of a change that a word or a leaf of a copy stands for.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    Removed,
    Added,
}

impl Mark {
    pub(super) const fn tint(self) -> &'static str {
        match self {
            Self::Removed => "md-removed",
            Self::Added => "md-added",
        }
    }

    pub(super) const fn word(self) -> (&'static str, &'static str) {
        match self {
            Self::Removed => ("del", "md-word-delete"),
            Self::Added => ("ins", "md-word-add"),
        }
    }
}
