use std::path::{Path, PathBuf};

use crate::reviewdb::events::{StoreEvent, StoreEvents, subscribe};

use crate::test_review::ReviewRepo;

pub(crate) struct StoreFeed(StoreEvents);

impl StoreFeed {
    pub(crate) fn on(repo: &ReviewRepo) -> Self {
        Self(subscribe(repo.context.data_dir()).unwrap())
    }

    pub(crate) fn is_live(&self) -> bool {
        self.0.sync()
    }

    pub(crate) fn announced(&self) -> Vec<StoreEvent> {
        assert!(self.is_live(), "the feed has ended");

        std::iter::from_fn(|| self.0.try_receive()).collect()
    }

    pub(crate) fn accounted_for(&self) -> i64 {
        self.0.baseline().unwrap()
    }
}

pub(crate) fn ring_dir(repo: &ReviewRepo) -> PathBuf {
    let dir = repo.context.data_dir().join("w");
    std::fs::create_dir_all(&dir).unwrap();

    dir
}

pub(crate) fn only_socket(repo: &ReviewRepo) -> PathBuf {
    let sockets: Vec<PathBuf> = std::fs::read_dir(ring_dir(repo))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let [socket] = sockets.as_slice() else {
        panic!("expected one socket, found {sockets:?}");
    };

    socket.clone()
}

pub(crate) fn bound_socket(path: &Path) -> std::os::unix::net::UnixListener {
    std::os::unix::net::UnixListener::bind(path).unwrap()
}
