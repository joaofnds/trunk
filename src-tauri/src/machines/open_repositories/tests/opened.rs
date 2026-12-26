use std::sync::{Arc, Mutex};

use crate::machines::open_repositories::OpenRepositories;

pub(super) fn open(paths: &[&str]) -> OpenRepositories {
    let paths = paths
        .iter()
        .map(|path| ((*path).to_owned(), None))
        .collect();

    OpenRepositories(Arc::new(Mutex::new(paths)))
}
