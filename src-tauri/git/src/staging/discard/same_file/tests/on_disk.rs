use std::fs::{self, File};
use std::path::PathBuf;
use std::time::Duration;

use cap_std::fs::{Dir, Metadata};
use tempfile::TempDir;

pub(super) const NAME: &str = "file";

pub(super) struct OnDisk {
    folder: TempDir,
}

impl OnDisk {
    pub(super) fn holding(text: &str) -> Self {
        let disk = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        fs::write(disk.path(), text).unwrap();

        disk
    }

    pub(super) fn path(&self) -> PathBuf {
        self.folder.path().join(NAME)
    }

    pub(super) fn metadata(&self) -> Metadata {
        self.folder().symlink_metadata(NAME).unwrap()
    }

    pub(super) fn folder(&self) -> Dir {
        Dir::open_ambient_dir(self.folder.path(), cap_std::ambient_authority()).unwrap()
    }

    pub(super) fn replace_with_a_copy(&self) {
        let copy = self.folder.path().join("copy");
        fs::copy(self.path(), &copy).unwrap();
        fs::rename(copy, self.path()).unwrap();
    }

    pub(super) fn keeping_its_time(&self, change: impl FnOnce()) {
        let modified = fs::metadata(self.path()).unwrap().modified().unwrap();
        change();

        self.open_to_write().set_modified(modified).unwrap();
    }

    pub(super) fn set_modified_a_second_later(&self) {
        let modified = fs::metadata(self.path()).unwrap().modified().unwrap();

        self.open_to_write()
            .set_modified(modified + Duration::from_secs(1))
            .unwrap();
    }

    fn open_to_write(&self) -> File {
        File::options().write(true).open(self.path()).unwrap()
    }
}
