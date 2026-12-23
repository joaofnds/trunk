//! Writes a repository as one pack instead of one loose file an object.

use std::io::Write as _;
use std::path::Path;

/// Point the repository at an object database whose only backend is in memory.
pub(super) fn keep_new_objects_in_memory<'odb>(
    repo: &git2::Repository,
    odb: &'odb git2::Odb<'static>,
) -> git2::Mempack<'odb> {
    let mempack = odb.add_new_mempack_backend(3).unwrap();
    repo.set_odb(odb).unwrap();
    mempack
}

/// Write every object a commit reaches from memory to the repository's disk as one pack.
pub(super) fn write_as_one_pack(repo: git2::Repository, root: &Path, mempack: &git2::Mempack<'_>) {
    let mut pack = git2::Buf::new();
    mempack.dump(&repo, &mut pack).unwrap();
    drop(repo);

    let on_disk = git2::Repository::open(root).unwrap();
    let odb = on_disk.odb().unwrap();
    let mut writer = odb.packwriter().unwrap();
    writer.write_all(&pack).unwrap();
    writer.commit().unwrap();
}
