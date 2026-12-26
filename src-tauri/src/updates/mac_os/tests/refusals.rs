use trunk_git::error::Code;

use crate::updates::fixture::{offered_update, updating_app};
use crate::updates::mac_os::{Version, refuse_unsupported};

pub(super) fn refusal(minimum: &str, running: Version) -> Option<Code> {
    let app = updating_app();
    let mut update = offered_update(&app);
    update.raw_json["platforms"]["darwin-aarch64"]["minimumOsVersion"] = minimum.into();

    refuse_unsupported(&update, running)
        .err()
        .map(|error| error.code)
}
