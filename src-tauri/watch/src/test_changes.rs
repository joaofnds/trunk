use std::path::{Path, PathBuf};

use crate::changes::{Changes, Paths};

pub(crate) fn paths(names: &[&str]) -> Changes {
    Changes::Paths(Paths::of(names.iter().map(PathBuf::from)).unwrap())
}

pub(crate) fn changed(root: &Path, relative: &[&str]) -> Changes {
    Changes::Paths(Paths::of(relative.iter().map(|path| root.join(path))).unwrap())
}
