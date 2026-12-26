use trunk_git::test_repo::fixture;

use crate::fixture::commit_files;
use crate::journeys::session::Session;

pub(super) fn scrolled_among_forty_commits() -> Session {
    let (dir, repo) = fixture();
    for number in 0..40 {
        let contents = format!("{number}\n");
        let message = format!("commit {number:02}");
        commit_files(&repo, &[("a.txt", Some(&contents))], &message);
    }
    let mut session = Session::open(dir, 150, 12);
    session.press(&"j".repeat(20));
    session.press("k");

    session
}
