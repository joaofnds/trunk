use std::process::Output;

use crate::cli::fixtures::binary::printed;

pub(super) fn listed(answer: Output) -> usize {
    printed(answer).lines().count()
}
