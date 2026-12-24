//! The key presses an agent names to a drive instance, such as `Meta+Shift+z`,
//! read into what an ANSI keyboard sends for them. It holds no `AppKit`, so the
//! suite runs its tests without the drive build.

use std::str::FromStr;

use serde::Deserialize;

/// The modifiers held through a press.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct Held {
    pub meta: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// One key pressed with the modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub held: Held,
    /// Its virtual key code (`kVK_ANSI_A` and the rest in Carbon's `Events.h`).
    pub code: u16,
    /// The character the press types, which `AppKit` calls `characters`.
    pub typed: char,
    /// The character it types with every modifier but Shift let go, which
    /// `AppKit` calls `charactersIgnoringModifiers`.
    pub label: char,
}

/// Why a combination names no key the drive can press.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum KeyError {
    Missing,
    Modifier(String),
    Unknown(String),
}

impl std::error::Error for KeyError {}

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "name a key to press"),
            Self::Modifier(name) => write!(f, "{name} is not Meta, Shift, Ctrl or Alt"),
            Self::Unknown(name) => write!(f, "{name} is not a key the drive can press"),
        }
    }
}

impl FromStr for Key {
    type Err = KeyError;

    fn from_str(combo: &str) -> Result<Self, KeyError> {
        let (modifiers, name) = split(combo)?;
        let mut held = Held::default();
        for modifier in modifiers.split('+').filter(|name| !name.is_empty()) {
            match modifier {
                "Meta" => held.meta = true,
                "Shift" => held.shift = true,
                "Ctrl" => held.ctrl = true,
                "Alt" => held.alt = true,
                other => return Err(KeyError::Modifier(other.into())),
            }
        }

        named(name, held)
            .or_else(|| printed(name, held))
            .ok_or_else(|| KeyError::Unknown(name.into()))
    }
}

/// The modifiers and the key they are held for. The key may be `+` itself.
fn split(combo: &str) -> Result<(&str, &str), KeyError> {
    let last = combo.char_indices().next_back().ok_or(KeyError::Missing)?.0;

    let Some(plus) = combo[..last].rfind('+') else {
        return Ok(("", combo));
    };
    Ok((&combo[..plus], &combo[plus + 1..]))
}

fn named(name: &str, held: Held) -> Option<Key> {
    let &(_, code, typed) = NAMED.iter().find(|(known, ..)| *known == name)?;
    let typed = if name == "Tab" && held.shift {
        BACK_TAB
    } else {
        typed
    };

    Some(Key {
        held,
        code,
        typed,
        label: typed,
    })
}

fn printed(name: &str, held: Held) -> Option<Key> {
    let mut chars = name.chars();
    let (Some(asked), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let &(code, plain, shifted) = PRINTED
        .iter()
        .find(|&&(_, plain, shifted)| asked == plain || asked == shifted)?;

    let shift = held.shift || asked == shifted;
    let label = if shift { shifted } else { plain };
    let typed = if held.ctrl && plain.is_ascii_lowercase() {
        char::from(plain as u8 & CONTROL)
    } else {
        label
    };
    Some(Key {
        held: Held { shift, ..held },
        code,
        typed,
        label,
    })
}

/// What Control leaves of a letter's ASCII code.
const CONTROL: u8 = 0x1f;

const BACK_TAB: char = '\u{19}';

/// The keys named by what they do, with the character `AppKit` gives each
/// (`NSEvent.h`'s function-key constants).
const NAMED: [(&str, u16, char); 27] = [
    ("Enter", 36, '\r'),
    ("Tab", 48, '\t'),
    ("Space", 49, ' '),
    ("Backspace", 51, '\u{7f}'),
    ("Escape", 53, '\u{1b}'),
    ("Delete", 117, '\u{f728}'),
    ("ArrowLeft", 123, '\u{f702}'),
    ("ArrowRight", 124, '\u{f703}'),
    ("ArrowDown", 125, '\u{f701}'),
    ("ArrowUp", 126, '\u{f700}'),
    ("Home", 115, '\u{f729}'),
    ("End", 119, '\u{f72b}'),
    ("PageUp", 116, '\u{f72c}'),
    ("PageDown", 121, '\u{f72d}'),
    ("ContextMenu", 110, '\u{f735}'),
    ("F1", 122, '\u{f704}'),
    ("F2", 120, '\u{f705}'),
    ("F3", 99, '\u{f706}'),
    ("F4", 118, '\u{f707}'),
    ("F5", 96, '\u{f708}'),
    ("F6", 97, '\u{f709}'),
    ("F7", 98, '\u{f70a}'),
    ("F8", 100, '\u{f70b}'),
    ("F9", 101, '\u{f70c}'),
    ("F10", 109, '\u{f70d}'),
    ("F11", 103, '\u{f70e}'),
    ("F12", 111, '\u{f70f}'),
];

/// The keys named by what they print on an ANSI keyboard, plain and with Shift.
const PRINTED: [(u16, char, char); 47] = [
    (0, 'a', 'A'),
    (11, 'b', 'B'),
    (8, 'c', 'C'),
    (2, 'd', 'D'),
    (14, 'e', 'E'),
    (3, 'f', 'F'),
    (5, 'g', 'G'),
    (4, 'h', 'H'),
    (34, 'i', 'I'),
    (38, 'j', 'J'),
    (40, 'k', 'K'),
    (37, 'l', 'L'),
    (46, 'm', 'M'),
    (45, 'n', 'N'),
    (31, 'o', 'O'),
    (35, 'p', 'P'),
    (12, 'q', 'Q'),
    (15, 'r', 'R'),
    (1, 's', 'S'),
    (17, 't', 'T'),
    (32, 'u', 'U'),
    (9, 'v', 'V'),
    (13, 'w', 'W'),
    (7, 'x', 'X'),
    (16, 'y', 'Y'),
    (6, 'z', 'Z'),
    (18, '1', '!'),
    (19, '2', '@'),
    (20, '3', '#'),
    (21, '4', '$'),
    (23, '5', '%'),
    (22, '6', '^'),
    (26, '7', '&'),
    (28, '8', '*'),
    (25, '9', '('),
    (29, '0', ')'),
    (27, '-', '_'),
    (24, '=', '+'),
    (33, '[', '{'),
    (30, ']', '}'),
    (42, '\\', '|'),
    (41, ';', ':'),
    (39, '\'', '"'),
    (43, ',', '<'),
    (47, '.', '>'),
    (44, '/', '?'),
    (50, '`', '~'),
];

#[cfg(test)]
mod tests;
