use crate::status::{Change, ChangedFile};
use crate::test_repo::file;

pub(super) fn renamed(from: &str, to: &str) -> ChangedFile {
    ChangedFile {
        old_path: Some(from.into()),
        ..file(to, Change::Renamed)
    }
}
