//! The name the window gives a repository on another machine.

const SCHEME: &str = "tailnet://";

/// A repository on another machine: `tailnet://<machine><absolute path>`.
#[derive(Debug, PartialEq, Eq)]
pub struct Name<'a> {
    pub machine: &'a str,
    /// The repository's path on that machine.
    pub path: &'a str,
}

impl<'a> Name<'a> {
    /// The name `text` is. `None` for anything else, which is a path on this machine.
    #[must_use]
    pub fn parse(text: &'a str) -> Option<Self> {
        let rest = text.strip_prefix(SCHEME)?;
        let path_starts = rest.find('/').filter(|at| *at > 0)?;
        let (machine, path) = rest.split_at(path_starts);

        Some(Self { machine, path })
    }

    /// The name of `path`, which `machine` answered, `None` when it is no path a
    /// repository there can have: not absolute, too long, holding a control
    /// character, or naming another machine once it follows the machine's name.
    #[must_use]
    pub fn answered_by(machine: &str, path: &str) -> Option<String> {
        if !path.starts_with('/') || path.len() > LONGEST || path.chars().any(char::is_control) {
            return None;
        }
        let name = Name { machine, path }.to_string();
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
mod tests {
    use super::*;

    #[test]
    fn a_name_is_written_the_way_it_is_read() {
        let name = Name {
            machine: "delta",
            path: "/Users/ada/code/trunk",
        };

        assert_eq!(name.to_string(), "tailnet://delta/Users/ada/code/trunk");
    }

    #[test]
    fn a_name_holds_the_machine_and_the_path_on_it() {
        assert_eq!(
            Name::parse("tailnet://delta/Users/ada/code/trunk"),
            Some(Name {
                machine: "delta",
                path: "/Users/ada/code/trunk",
            })
        );
    }

    #[test]
    fn a_path_on_this_machine_is_no_name() {
        assert_eq!(Name::parse("/Users/ada/code/trunk"), None);
    }

    #[test]
    fn a_name_without_a_machine_is_no_name() {
        assert_eq!(Name::parse("tailnet:///Users/ada/code/trunk"), None);
    }

    #[test]
    fn a_name_without_a_path_is_no_name() {
        assert_eq!(Name::parse("tailnet://delta"), None);
    }
}
