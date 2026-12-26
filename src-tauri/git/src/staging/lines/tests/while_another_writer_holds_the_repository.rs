use super::actions::{discard_hunk, stage_hunk, unstage_hunk};
use super::hunks::{staged_hunk, unstaged_hunk};
use crate::test_lines::numbered;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, stage_path};

fn edited() -> TestRepository {
    let repository = one_commit();
    repository.write("file.txt", "changed");

    repository
}

#[test]
fn staging_a_hunk_waits_and_keeps_the_file_it_stages() {
    let repository = edited();
    let shown = unstaged_hunk(&repository.repo(), "file.txt", 0);

    repository
        .act_while_another_writer_stages("a.txt", || {
            stage_hunk(&repository.repo(), "file.txt", &shown).unwrap();
            Ok(())
        })
        .unwrap();

    assert_eq!(repository.staged_content("file.txt"), "changed");
    assert_eq!(repository.paths_staged_over_head(), ["a.txt", "file.txt"]);
}

#[test]
fn unstaging_a_hunk_waits_and_keeps_the_file_it_stages() {
    let repository = edited();
    stage_path(&repository.repo(), "file.txt");
    let shown = staged_hunk(&repository.repo(), "file.txt", 0);

    repository
        .act_while_another_writer_stages("a.txt", || {
            unstage_hunk(&repository.repo(), "file.txt", &shown).unwrap();
            Ok(())
        })
        .unwrap();

    assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn discarding_a_hunk_waits_and_keeps_the_line_it_edits() {
    let repository = TestRepository::builder()
        .with_file("file.txt", &numbered(&[]))
        .with_commit("Initial commit")
        .build();
    repository.write("file.txt", numbered(&[2]));
    let shown = unstaged_hunk(&repository.repo(), "file.txt", 0);
    let file = repository.repo_path().join("file.txt");

    repository
        .act_while_another_writer(
            |_| std::fs::read_to_string(&file).unwrap(),
            |_, read| {
                repository.write("file.txt", read.replace("line 29\n", "line 29 rewritten\n"));
            },
            || {
                discard_hunk(&repository.repo(), "file.txt", &shown).unwrap();
                Ok(())
            },
        )
        .unwrap();

    repository.assert_file_content("file.txt", &numbered(&[29]));
}
