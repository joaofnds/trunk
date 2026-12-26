use super::{Batch, PathKind};

pub(super) fn batch(kinds: &[PathKind]) -> Batch {
    Batch::Paths(kinds.iter().map(|&kind| ("path".into(), kind)).collect())
}
