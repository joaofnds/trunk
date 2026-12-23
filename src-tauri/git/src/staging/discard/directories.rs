//! Directories of the working tree, opened without following a link.

use std::io;
use std::path::Path;

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use git2::Repository;

pub(super) fn open_parent(repo: &Repository, path: &Path) -> io::Result<Dir> {
    descend(working_tree(repo)?, path)
}

pub(in crate::staging) fn working_tree(repo: &Repository) -> io::Result<Dir> {
    let root = repo
        .workdir()
        .ok_or_else(|| io::Error::other("No working tree"))?;

    Dir::open_ambient_dir(root, cap_std::ambient_authority())
}

pub(super) fn descend(mut parent: Dir, path: &Path) -> io::Result<Dir> {
    for component in path
        .parent()
        .ok_or_else(|| io::Error::other("Missing parent"))?
    {
        parent = parent.open_dir_nofollow(component)?;
    }

    Ok(parent)
}
