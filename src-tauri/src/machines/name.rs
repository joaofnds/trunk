//! The name the window gives a repository on another machine.

const SCHEME: &str = "tailnet://";

/// A repository on another machine: `tailnet://<machine><absolute path>`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Name<'a> {
    pub machine: &'a str,
    /// The repository's path on that machine.
    pub path: &'a str,
}

impl<'a> Name<'a> {
    /// The name `text` is. `None` for anything else, which is a path on this machine.
    #[must_use]
    pub(crate) fn parse(text: &'a str) -> Option<Self> {
        let rest = text.strip_prefix(SCHEME)?;
        let path_starts = rest.find('/').filter(|at| *at > 0)?;
        let (machine, path) = rest.split_at(path_starts);

        Some(Self { machine, path })
    }

    /// The name as text, `None` when the path, which the machine answered, is none a
    /// repository there can have: not absolute, too long, holding a control
    /// character, or naming another machine once it follows the machine's name.
    #[must_use]
    pub(crate) fn checked(&self) -> Option<String> {
        let Self { machine, path } = *self;
        if !path.starts_with('/') || path.len() > LONGEST || path.chars().any(char::is_control) {
            return None;
        }
        let name = self.to_string();
        let read = Name::parse(&name)?;

        (read.machine == machine && read.path == path).then_some(name)
    }
}

/// The longest path the window takes from a machine, in bytes, the most macOS lets a
/// path have (`PATH_MAX` in `sys/syslimits.h`).
const LONGEST: usize = 1024;

impl std::fmt::Display for Name<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{SCHEME}{}{}", self.machine, self.path)
    }
}

#[cfg(test)]
mod tests;
