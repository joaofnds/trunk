use std::path::{Path, PathBuf};

use trunk_review::reviewdb::events::{StoreEvent, StoreEvents, subscribe};

use super::review_repo::ReviewRepo;

/// A subscription to what other connections commit to a repository's store.
pub(crate) struct StoreFeed(StoreEvents);

impl StoreFeed {
    pub(crate) fn on(repo: &ReviewRepo) -> Self {
        Self(subscribe(repo.ctx.data_dir()).unwrap())
    }

    /// Whether the feed answers once it has processed every ring delivered so far.
    pub(crate) fn is_live(&self) -> bool {
        self.0.sync()
    }

    /// Everything announced for the rings delivered so far, since the last time it was asked.
    pub(crate) fn announced(&self) -> Vec<StoreEvent> {
        assert!(self.is_live(), "the feed has ended");

        std::iter::from_fn(|| self.0.try_recv()).collect()
    }

    /// The revision the subscriber has accounted for, by reading it as it subscribed or by
    /// announcing it since.
    pub(crate) fn accounted_for(&self) -> i64 {
        self.0.baseline().unwrap()
    }
}

/// Where the subscribers of `repo`'s store bind their sockets, created when none has yet.
pub(crate) fn ring_dir(repo: &ReviewRepo) -> PathBuf {
    let dir = repo.ctx.data_dir().join("w");
    std::fs::create_dir_all(&dir).unwrap();

    dir
}

/// The socket of the one subscriber `repo`'s store has.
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

/// A socket at `path` that nothing accepts on.
pub(crate) fn bound_socket(path: &Path) -> std::os::unix::net::UnixListener {
    std::os::unix::net::UnixListener::bind(path).unwrap()
}
