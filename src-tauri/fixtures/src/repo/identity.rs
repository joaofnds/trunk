//! Who writes a commit, and when.

use git2::Time;

/// Who authors and commits: fixed per case so the author column is the same on every
/// machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub name: &'static str,
    pub email: &'static str,
}

/// Midnight on 1 January 2026, UTC.
const FIRST_DAY_SECS: i64 = 1_767_225_600;
const DAY_SECS: i64 = 86_400;

impl Identity {
    /// This identity `day` days after the first of January 2026, the day most cases start.
    #[must_use]
    pub const fn on_day(self, day: i64) -> Signature {
        self.at(FIRST_DAY_SECS + day * DAY_SECS)
    }

    /// This identity at a pinned instant, UTC.
    #[must_use]
    pub const fn at(self, secs: i64) -> Signature {
        Signature {
            identity: self,
            secs,
        }
    }
}

/// An identity at a pinned instant, offset zero: what the shell passed as
/// `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signature {
    identity: Identity,
    secs: i64,
}

impl Signature {
    #[must_use]
    pub const fn identity(self) -> Identity {
        self.identity
    }

    #[must_use]
    pub const fn secs(self) -> i64 {
        self.secs
    }

    pub(super) fn to_git2(self) -> git2::Signature<'static> {
        git2::Signature::new(
            self.identity.name,
            self.identity.email,
            &Time::new(self.secs, 0),
        )
        .expect("a fixture identity is a valid signature")
    }
}
