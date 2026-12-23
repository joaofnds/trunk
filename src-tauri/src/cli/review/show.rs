//! `trunk review show`: one review as its full document.

use super::output::print;
use std::io::Write;
use std::path::Path;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::doc::{self, Shown};
use trunk_review::reviewdb::{Store, visible};

pub(super) fn show(
    store: &Store,
    canonical: &Path,
    id: &str,
    environment: &Environment,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let review = store.read(|conn| visible::review(conn, canonical, id))?;

    // Discovery refuses a bare repository, so the path the store keys by is
    // always a working directory with its repository beside it.
    let text = doc::render_review_doc(
        store,
        canonical,
        &review.id,
        Channel::Agent,
        &Shown::Every,
        Some(canonical),
        &canonical.join(".git"),
        environment,
    )?;

    print(out, &text)
}
