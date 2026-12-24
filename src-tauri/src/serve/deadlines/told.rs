use std::io::BufRead;
use std::sync::Arc;

use tokio::sync::Semaphore;

use super::Deadline;

/// Each deadline a test tells, by the name it writes.
const NAMED: [(&str, Deadline); 4] = [
    ("head", Deadline::Head),
    ("tailscale", Deadline::Tailscale),
    ("sessions", Deadline::Sessions),
    ("update", Deadline::Update),
];

/// The deadlines a test has said passed and no wait has taken yet, by name.
pub(super) struct Told {
    head: Semaphore,
    tailscale: Semaphore,
    sessions: Semaphore,
    update: Semaphore,
}

impl Told {
    /// Read the names of passed deadlines from `input` on a thread of its own.
    pub(super) fn reading(input: impl std::io::Read + Send + 'static) -> Arc<Self> {
        let told = Arc::new(Self {
            head: Semaphore::new(0),
            tailscale: Semaphore::new(0),
            sessions: Semaphore::new(0),
            update: Semaphore::new(0),
        });
        let telling = Arc::clone(&told);
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(input).lines() {
                let Ok(line) = line else { return };
                let Some(&(_, deadline)) = NAMED.iter().find(|(name, _)| *name == line.trim())
                else {
                    continue;
                };
                if let Some(passing) = telling.of(deadline) {
                    passing.add_permits(1);
                }
            }
        });

        told
    }

    /// Returns once a test has told `deadline` passed, and says so, so the test
    /// can tell a wait it told has taken the name it wrote.
    pub(super) async fn passed(&self, deadline: Deadline) {
        let Some(passing) = self.of(deadline) else {
            return std::future::pending().await;
        };

        if let Ok(permit) = passing.acquire().await {
            permit.forget();
        }
        if let Some((name, _)) = NAMED.iter().find(|(_, named)| *named == deadline) {
            crate::serve::listen::say(&format!("passed {name}"));
        }
    }

    /// What a test tells by when `deadline` passes, or `None` for one no test
    /// tells.
    const fn of(&self, deadline: Deadline) -> Option<&Semaphore> {
        match deadline {
            Deadline::Head => Some(&self.head),
            Deadline::Accounts | Deadline::Retry => None,
            Deadline::Tailscale => Some(&self.tailscale),
            Deadline::Sessions => Some(&self.sessions),
            Deadline::Update => Some(&self.update),
        }
    }
}
