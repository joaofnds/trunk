use trunk_fixtures::repo::Repo;

use super::QA;

pub(crate) fn two_commits(repo: &mut Repo) {
    repo.write("notes.txt", "v1\n");
    repo.add(&["notes.txt"]);
    repo.commit(QA.at(1_750_000_000), "Add notes");
    repo.write("notes.txt", "v2\n");
    repo.add(&["notes.txt"]);
    repo.commit(QA.at(1_750_003_600), "Revise notes");
}
