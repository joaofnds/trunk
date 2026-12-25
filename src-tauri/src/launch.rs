/// A process is a CLI invocation, a server for a window on another machine, or a
/// GUI launch.
///
/// Naming every arm keeps "start the GUI" from being the absence of a value:
/// a word outside the CLI set is a bundled app's own file argument or a bare
/// `trunk`, not a mistyped verb.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Launch<'a> {
    Cli(&'a [String]),
    Serve(&'a [String]),
    Gui,
}

impl<'a> Launch<'a> {
    const CLI_WORDS: [&'static str; 6] = ["review", "help", "--help", "-h", "--version", "-V"];

    #[must_use]
    pub(crate) fn of(args: &'a [String]) -> Self {
        match args.get(1) {
            Some(word) if Self::CLI_WORDS.contains(&word.as_str()) => Self::Cli(args),
            Some(word) if word == "serve" => Self::Serve(&args[2..]),
            _ => Self::Gui,
        }
    }
}

#[cfg(test)]
mod tests;
