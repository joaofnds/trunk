use std::io::Write as _;

use git2::{Buf, FileMode, Odb, Repository};

/// libgit2 gives its loose and pack backends priorities 1 and 2, and reads the highest
/// first.
const AHEAD_OF_THE_DISK_BACKENDS: i32 = 3;

/// Runs `build` with the objects it writes to `repository` held in memory, then stores
/// every object a commit reaches as one pack.
///
/// Written loose, n commits read on the order of n² object headers, which a busy disk
/// turns into minutes.
///
/// # Panics
///
/// When a ref or the index names an object no commit reaches, since that one is lost
/// with the memory.
pub fn in_one_pack<T>(
    owner: &mut T,
    repository: impl Fn(&mut T) -> &mut Repository,
    build: impl FnOnce(&mut T),
) {
    let memory = Odb::new().expect("create an object database");
    let pending = memory
        .add_new_mempack_backend(AHEAD_OF_THE_DISK_BACKENDS)
        .expect("hold new objects in memory");
    let repo = repository(owner);
    let objects = repo.path().join("objects");
    memory
        .add_disk_alternate(objects.to_str().expect("a fixture path is utf-8"))
        .expect("read the objects already on disk");
    repo.set_odb(&memory).expect("send new objects to memory");

    build(owner);

    let repo = repository(owner);
    let mut pack = Buf::new();
    pending
        .dump(repo, &mut pack)
        .expect("pack the objects held in memory");
    *repo = Repository::open(repo.path()).expect("reopen on the disk's objects");
    write_pack(repo, &pack);

    assert_every_name_resolves(repo);
}

fn write_pack(repo: &Repository, pack: &[u8]) {
    let disk = repo.odb().expect("open the object database");
    let mut writer = disk.packwriter().expect("start writing a pack");

    writer.write_all(pack).expect("write the pack");
    writer.commit().expect("index the pack");
}

fn assert_every_name_resolves(repo: &Repository) {
    let disk = repo.odb().expect("open the object database");
    let references = repo.references().expect("list the references");
    for reference in references.map(|reference| reference.expect("read a reference")) {
        if let Some(target) = reference.target() {
            assert!(
                disk.exists(target),
                "{} names {target}, which no commit reaches",
                reference.name().unwrap_or("a reference")
            );
        }
    }

    let index = repo.index().expect("open the index");
    for entry in index
        .iter()
        .filter(|entry| entry.mode != u32::from(FileMode::Commit))
    {
        assert!(
            disk.exists(entry.id),
            "the index names {}, which no commit reaches",
            String::from_utf8_lossy(&entry.path)
        );
    }
}
