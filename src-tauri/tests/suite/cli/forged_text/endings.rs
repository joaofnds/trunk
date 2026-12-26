use trunk_review::reviewdb::ids::ThreadId;

use crate::cli::fixtures::output::section_of;
use crate::cli::fixtures::reviewed::Reviewed;

pub(super) fn assert_ends_as_the_cli_says(repo: &Reviewed, thread: &ThreadId) {
    let printed = repo.printed_by(&["thread", thread.as_str()]);

    let section = section_of(&printed);
    let (rule, trailer) = printed[section.len()..].split_once('\n').unwrap();
    assert!(section.contains("Review: FORGED"), "{section}");
    assert!(section.lines().all(|line| line != rule), "{section}");
    assert_eq!(
        trailer,
        format!(
            "Review: {}\nState: open\nYou can: reply, address\n",
            repo.sent
        )
    );
}
