/// 2026-01-01T00:00:00Z, the same base `scripts/qa-*-fixtures.sh` pin. Commits are spaced a
/// day apart because the graph sorts with `TOPOLOGICAL | TIME`: same-second commits sort
/// arbitrarily and can render a coincidentally-correct layout.
const FIXTURE_BASE_SECS: i64 = 1_767_225_600;
const FIXTURE_DAY_SECS: i64 = 86_400;

/// A signature pinned to `secs`, so a rebuild of one shape produces byte-identical history.
pub(super) fn pinned_signature(secs: i64) -> git2::Signature<'static> {
    git2::Signature::new("Test User", "test@example.com", &git2::Time::new(secs, 0))
        .expect("build a pinned signature")
}

/// Where every step that writes a commit takes its day from. `repo.signature()` reads the wall
/// clock, under which two builds of one shape have different OIDs and the graph's
/// `TOPOLOGICAL | TIME` sort resolves by tie-break.
pub(super) struct Clock {
    secs: i64,
}

impl Clock {
    pub(super) const fn new() -> Self {
        Self {
            secs: FIXTURE_BASE_SECS,
        }
    }

    pub(super) fn next_day(&mut self) -> git2::Signature<'static> {
        let signature = pinned_signature(self.secs);
        self.secs += FIXTURE_DAY_SECS;

        signature
    }
}
