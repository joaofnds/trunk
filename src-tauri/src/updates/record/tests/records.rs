use semver::Version;

use crate::updates::record::Record;

pub(super) fn prepared() -> Record {
    Record {
        installing: Some(Version::new(1, 1, 0)),
    }
}
