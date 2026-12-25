use git2::Time;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub name: &'static str,
    pub email: &'static str,
}

/// Midnight on 1 January 2026, UTC.
const FIRST_DAY_SECS: i64 = 1_767_225_600;
const DAY_SECS: i64 = 86_400;

impl Identity {
    #[must_use]
    pub const fn on_day(self, day: i64) -> Signature {
        self.at(FIRST_DAY_SECS + day * DAY_SECS)
    }

    #[must_use]
    pub const fn at(self, secs: i64) -> Signature {
        Signature {
            identity: self,
            secs,
        }
    }
}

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
