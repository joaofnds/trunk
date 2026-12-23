//! `trunk review guide`: the procedure an agent follows.

use super::output::print;
use std::io::Write;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

/// The agent guide, naming the binary that answers its commands.
pub(super) fn guide(environment: &Environment, out: &mut dyn Write) -> Result<(), TrunkError> {
    let exe = trunk_review::doc::answering_binary(environment)?;

    print(out, &trunk_review::guide::render(&exe))
}
