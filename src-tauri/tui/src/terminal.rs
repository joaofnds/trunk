//! Which characters the terminal draws the graph in.
//!
//! The branch drawing characters sit in the Private Use Area, so a terminal that does not
//! draw them itself shows whatever its font puts there, often an unrelated icon. Only a
//! terminal known to draw them gets them: kitty, which defined the set, Ghostty, and Rex,
//! which is built on Ghostty's library.

use std::io::{IsTerminal, Write};
use std::time::Duration;

use trunk_git::environment::Environment;

use crate::clock::{self, Stopwatch};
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
pub fn detect(environment: &Environment) -> Glyphs {
    if let Some(glyphs) = from_env(|name| environment.text(name)) {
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
        if !clock::readable_within(stdin, left)? {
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
mod tests;
