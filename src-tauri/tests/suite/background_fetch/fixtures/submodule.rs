use git2::{IndexEntry, IndexTime, Oid, Repository};

use crate::background_fetch::fixtures::remotes::RemoteFixture;

const FOLDER: &str = "module";
const A_SUBMODULE: u32 = 0o160_000;

/// A clone holding a clone of its own as a submodule, each a commit behind its remote.
pub(crate) struct Submodule {
    pub parent: RemoteFixture,
    pub update: Oid,
    _remote: RemoteFixture,
}

impl Submodule {
    pub(crate) fn fetched_with_its_parent() -> Self {
        let parent = RemoteFixture::new();
        let remote = RemoteFixture::new();
        let folder = parent.clone.path().join(FOLDER);
        let module = Repository::clone(remote.address(), &folder).unwrap();
        std::fs::write(
            parent.clone.path().join(".gitmodules"),
            format!(
                "[submodule \"{FOLDER}\"]\n\tpath = {FOLDER}\n\turl = {}\n",
                remote.address()
            ),
        )
        .unwrap();
        let mut index = parent.clone().index().unwrap();
        index
            .add(&held_at(module.head().unwrap().target().unwrap()))
            .unwrap();
        index.write().unwrap();
        parent.set("fetch.recurseSubmodules", "true");
        parent.advance_main();

        Self {
            update: remote.advance_main(),
            parent,
            _remote: remote,
        }
    }

    pub(crate) fn repack_whenever_git_may(&self) {
        for repo in self.repositories() {
            let mut config = repo.config().unwrap();
            config.set_bool("maintenance.autoDetach", false).unwrap();
            config
                .set_bool("maintenance.commit-graph.enabled", true)
                .unwrap();
            config.set_i32("maintenance.commit-graph.auto", -1).unwrap();
        }
    }

    pub(crate) fn repacked(&self) -> [bool; 2] {
        self.repositories()
            .map(|repo| repo.path().join("objects/info/commit-graphs").exists())
    }

    pub(crate) fn seen_main(&self) -> Oid {
        let [_, module] = self.repositories();

        module.refname_to_id("refs/remotes/origin/main").unwrap()
    }

    fn repositories(&self) -> [Repository; 2] {
        let module = self.parent.clone.path().join(FOLDER);

        [self.parent.clone(), Repository::open(module).unwrap()]
    }
}

fn held_at(id: Oid) -> IndexEntry {
    IndexEntry {
        ctime: IndexTime::new(0, 0),
        mtime: IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode: A_SUBMODULE,
        uid: 0,
        gid: 0,
        file_size: 0,
        id,
        flags: 0,
        flags_extended: 0,
        path: FOLDER.as_bytes().to_vec(),
    }
}
