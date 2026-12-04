//! Which characters the terminal draws the graph in.
//!
//! The branch drawing characters sit in the Private Use Area, so a terminal that does not
//! draw them itself shows whatever its font puts there, often an unrelated icon. Only a
//! terminal known to draw them gets them: kitty, which defined the set, Ghostty, and Rex,
//! which is built on Ghostty's library.

use std::io::{IsTerminal, Write};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::clock::Stopwatch;
use crate::rails::Glyphs;

/// Overrides the choice: `branch` or `box`.
pub const OVERRIDE: &str = "TRUNK_TUI_GLYPHS";

/// The set the environment settles, read through `var`, or `None` when it settles none.
#[must_use]
pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<Glyphs> {
    match var(OVERRIDE).as_deref() {
        Some("branch") => return Some(Glyphs::Branch),
        Some("box") => return Some(Glyphs::Box),
        _ => {}
    }

    let term = var("TERM").unwrap_or_default();
    let program = var("TERM_PROGRAM").unwrap_or_default();
    let known = matches!(term.as_str(), "xterm-kitty" | "xterm-ghostty")
        || program.eq_ignore_ascii_case("ghostty");

    known.then_some(Glyphs::Branch)
}

/// The set for the terminal that sent `reply` to an XTVERSION query, `ESC P > | name
/// version ESC \`. A terminal that sent none gets the box set.
#[must_use]
pub fn from_xtversion(reply: &[u8]) -> Glyphs {
    const START: &[u8] = b"\x1bP>|";

    let name = reply
        .windows(START.len())
        .position(|window| window == START)
        .map(|at| &reply[at + START.len()..])
        .map(|rest| {
            let end = rest
                .iter()
                .position(|&byte| byte == 0x1b)
                .unwrap_or(rest.len());
            String::from_utf8_lossy(&rest[..end]).to_ascii_lowercase()
        })
        .unwrap_or_default();
    let known = ["kitty", "ghostty", "rex"]
        .iter()
        .any(|terminal| name.starts_with(terminal));

    if known { Glyphs::Branch } else { Glyphs::Box }
}

/// The set this terminal draws: from the environment, or else from asking the terminal
/// its name. Call it in raw mode and before anything else reads input, since the answer
/// arrives as input.
#[must_use]
pub fn detect() -> Glyphs {
    if let Some(glyphs) = from_env(|name| std::env::var(name).ok()) {
        return glyphs;
    }

    from_xtversion(&ask_version().unwrap_or_default())
}

/// Sends XTVERSION, then a primary device attributes query, which every terminal answers,
/// and reads until that answer arrives, so a terminal that ignores XTVERSION costs one
/// round trip rather than a timeout.
fn ask_version() -> std::io::Result<Vec<u8>> {
    /// How long a terminal that answers nothing at all holds up the start.
    const PATIENCE: Duration = Duration::from_millis(500);

    if !std::io::stdin().is_terminal() {
        return Ok(Vec::new());
    }
    let mut stdout = std::io::stdout();
    stdout.write_all(b"\x1b[>0q\x1b[c")?;
    stdout.flush()?;

    let stdin = rustix::stdio::stdin();
    let waited = Stopwatch::start();
    let mut reply = Vec::new();
    let mut chunk = [0_u8; 256];
    while !answered_attributes(&reply) {
        let left = PATIENCE.saturating_sub(waited.elapsed());
        if left.is_zero() {
            break;
        }
        let timeout = Timespec::try_from(left).map_err(std::io::Error::other)?;
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        if poll(&mut fds, Some(&timeout))? == 0 {
            break;
        }
        let read = rustix::io::read(stdin, &mut chunk)?;
        if read == 0 {
            break;
        }
        reply.extend_from_slice(&chunk[..read]);
    }

    Ok(reply)
}

/// Whether `reply` holds a primary device attributes answer, `ESC [ ? … c`.
fn answered_attributes(reply: &[u8]) -> bool {
    reply
        .windows(3)
        .position(|window| window == b"\x1b[?")
        .is_some_and(|at| reply[at..].contains(&b'c'))
}

#[cfg(test)]
mod tests {
    use super::{answered_attributes, from_env, from_xtversion};
    use crate::rails::Glyphs;

    fn env<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn kitty_and_ghostty_are_known_by_their_term() {
        for term in ["xterm-kitty", "xterm-ghostty"] {
            assert_eq!(
                from_env(env(&[("TERM", term)])),
                Some(Glyphs::Branch),
                "{term}"
            );
        }
    }

    #[test]
    fn ghostty_is_known_by_its_program_name() {
        let vars = [("TERM", "xterm-256color"), ("TERM_PROGRAM", "ghostty")];

        assert_eq!(from_env(env(&vars)), Some(Glyphs::Branch));
    }

    #[test]
    fn another_terminal_is_left_to_the_query() {
        let vars = [
            ("TERM", "xterm-256color"),
            ("TERM_PROGRAM", "Apple_Terminal"),
        ];

        assert_eq!(from_env(env(&vars)), None);
    }

    #[test]
    fn the_override_wins_either_way() {
        let forced_box = [("TERM", "xterm-kitty"), ("TRUNK_TUI_GLYPHS", "box")];
        let forced_branch = [("TERM", "dumb"), ("TRUNK_TUI_GLYPHS", "branch")];

        assert_eq!(from_env(env(&forced_box)), Some(Glyphs::Box));
        assert_eq!(from_env(env(&forced_branch)), Some(Glyphs::Branch));
    }

    #[test]
    fn rex_kitty_and_ghostty_are_known_by_their_xtversion_reply() {
        for reply in [
            &b"\x1bP>|rex 1.0.0\x1b\\\x1b[?62;22c"[..],
            b"\x1bP>|kitty(0.39.1)\x1b\\\x1b[?62;c",
            b"\x1bP>|ghostty 1.2.0\x1b\\\x1b[?62;22c",
        ] {
            assert_eq!(from_xtversion(reply), Glyphs::Branch, "{reply:?}");
        }
    }

    #[test]
    fn another_or_no_xtversion_reply_gets_the_box_set() {
        assert_eq!(
            from_xtversion(b"\x1bP>|tmux 3.5\x1b\\\x1b[?1;2c"),
            Glyphs::Box
        );
        assert_eq!(from_xtversion(b"\x1b[?1;2c"), Glyphs::Box);
        assert_eq!(from_xtversion(b""), Glyphs::Box);
    }

    #[test]
    fn the_wait_ends_when_the_device_attributes_answer_is_whole() {
        assert!(!answered_attributes(b"\x1bP>|rex 1.0\x1b\\\x1b[?62;2"));
        assert!(answered_attributes(b"\x1bP>|rex 1.0\x1b\\\x1b[?62;22c"));
    }
}
