use git2::{Index, IndexEntry, IndexTime, Oid, Repository, Tree};

use super::files::File;

pub(super) fn index_of(repo: &Repository, files: &[File]) -> Index {
    let mut index = Index::new().unwrap();
    for file in files {
        index
            .add(&IndexEntry {
                ctime: IndexTime::new(0, 0),
                mtime: IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: file.mode.into(),
                uid: 0,
                gid: 0,
                file_size: 0,
                id: repo.blob(file.contents.as_bytes()).unwrap(),
                flags: 0,
                flags_extended: 0,
                path: file.path.clone().into_bytes(),
            })
            .unwrap();
    }

    index
}

pub(super) fn tree_of<'r>(repo: &'r Repository, files: &[File]) -> Tree<'r> {
    let id: Oid = index_of(repo, files).write_tree_to(repo).unwrap();
    repo.find_tree(id).unwrap()
}
