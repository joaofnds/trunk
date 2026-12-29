use clap::Parser;

use crate::cli::review::ReviewCmd;

#[derive(Parser)]
pub(super) struct Harness {
    #[command(subcommand)]
    cmd: ReviewCmd,
}

pub(super) fn try_parse(words: &[&str]) -> Result<ReviewCmd, clap::Error> {
    let mut argv = vec!["review"];
    argv.extend_from_slice(words);

    Harness::try_parse_from(argv).map(|h| h.cmd)
}

pub(super) fn parse(args: &[&str]) -> ReviewCmd {
    try_parse(args).unwrap_or_else(|error| panic!("{args:?} must parse, got {error}"))
}
