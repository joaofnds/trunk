//! Building many commits without a loose object for each.

use git2::{Buf, Odb, Repository};
use std::io::Write as _;

use super::{GITLINK_MODE, Repo};

/// libgit2 gives its loose and pack backends priorities 1 and 2, and reads the highest
/// first.
const AHEAD_OF_THE_DISK_BACKENDS: i32 = 3;

impl Repo {
    /// Runs `build` with the objects it writes held in memory, then stores every object a
    /// commit reaches as one pack. Panics if a ref or the index names any other object,
    /// since that one is lost with the memory. Without it, n commits over loose objects
    /// read on the order of n² object headers, which a busy disk turns into minutes.
    pub fn in_one_pack(&mut self, build: impl FnOnce(&mut Self)) {
        let objects = self.repo.path().join("objects");
        let odb = Odb::new().expect("create an object database");
        let pending = odb
            .add_new_mempack_backend(AHEAD_OF_THE_DISK_BACKENDS)
            .expect("hold new objects in memory");
        odb.add_disk_alternate(objects.to_str().expect("a fixture path is utf-8"))
            .expect("read the objects already on disk");
        self.repo.set_odb(&odb).expect("send new objects to memory");

        build(self);

        let mut pack = Buf::new();
        pending
            .dump(&self.repo, &mut pack)
            .expect("pack the objects held in memory");
        self.repo = Repository::open(&self.workdir).expect("reopen on the disk's objects");
        let disk = self.repo.odb().expect("open the object database");
        let mut writer = disk.packwriter().expect("start writing a pack");
        writer.write_all(&pack).expect("write the pack");
        writer.commit().expect("index the pack");

        self.assert_every_name_resolves(&disk);
    }

    fn assert_every_name_resolves(&self, odb: &Odb<'_>) {
        let references = self.repo.references().expect("list the references");
        for reference in references.map(|reference| reference.expect("read a reference")) {
            if let Some(target) = reference.target() {
                assert!(
                    odb.exists(target),
                    "{} names {target}, which no commit reaches",
                    reference.name().unwrap_or("a reference")
                );
            }
        }
        for entry in self
            .index()
            .iter()
            .filter(|entry| entry.mode != GITLINK_MODE)
        {
            assert!(
                odb.exists(entry.id),
                "the index names {}, which no commit reaches",
                String::from_utf8_lossy(&entry.path)
            );
        }
    }
}
