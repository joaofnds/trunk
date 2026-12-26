use std::path::PathBuf;

use crate::changes::{Changes, Paths};

pub(crate) fn paths(names: &[&str]) -> Changes {
    Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
}
