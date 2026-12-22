use super::{End, Hunk, Move, apply, map_line, overlaps};
use std::path::Path;

const fn hunk(old_start: u32, old_lines: u32, new_start: u32, new_lines: u32) -> Hunk {
    Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
    }
}

#[test]
fn a_line_below_an_insertion_shifts_down_by_the_inserted_lines() {
    assert_eq!(map_line(&[hunk(0, 0, 1, 2)], 4, End::Start), 6);
}

#[test]
fn a_line_above_a_change_keeps_its_number() {
    assert_eq!(map_line(&[hunk(7, 1, 7, 3)], 4, End::Start), 4);
}

#[test]
fn a_deleted_line_lands_on_the_line_after_the_gap() {
    assert_eq!(map_line(&[hunk(3, 2, 2, 0)], 4, End::Start), 3);
}

#[test]
fn each_end_of_a_partly_changed_range_maps_on_its_own() {
    let hunks = [hunk(4, 1, 4, 2)];

    let range = (
        map_line(&hunks, 2, End::Start),
        map_line(&hunks, 5, End::End),
    );

    assert_eq!(range, (2, 6));
}

#[test]
fn the_end_of_a_range_inside_a_replacement_takes_the_replacements_last_line() {
    assert_eq!(map_line(&[hunk(4, 1, 4, 3)], 4, End::End), 6);
}

#[test]
fn an_insertion_between_two_lines_of_the_range_changes_its_code() {
    assert!(overlaps(&hunk(2, 0, 3, 1), 2, 3));
}

#[test]
fn an_insertion_at_either_boundary_leaves_its_code_unchanged() {
    assert!(!overlaps(&hunk(1, 0, 2, 1), 2, 3));
    assert!(!overlaps(&hunk(3, 0, 4, 1), 2, 3));
}

#[test]
fn a_hunk_touching_one_line_of_the_range_changes_its_code() {
    assert!(overlaps(&hunk(3, 1, 3, 1), 2, 3));
}

#[test]
fn the_patch_id_is_the_one_git_patch_id_stable_prints() {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let signature = git2::Signature::new("T", "t@example.com", &git2::Time::new(1, 0)).unwrap();
    let mut parent = None;
    for content in ["one\ntwo\nthree\n", "zero\none\ntwo\nthree\nfour\n"] {
        std::fs::write(dir.path().join("a.txt"), content).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("a.txt")).unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parents: Vec<_> = parent.iter().collect();
        let oid = repo
            .commit(None, &signature, &signature, "c", &tree, &parents)
            .unwrap();
        parent = Some(repo.find_commit(oid).unwrap());
    }
    let commit = parent.unwrap();
    let shown = std::process::Command::new("git")
        .args([
            "show",
            "--no-color",
            "--format=%H",
            &commit.id().to_string(),
        ])
        .current_dir(dir.path())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let mut stable = std::process::Command::new("git")
        .args(["patch-id", "--stable"])
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut stable.stdin.take().unwrap(), &shown.stdout).unwrap();
    let printed = String::from_utf8(stable.wait_with_output().unwrap().stdout).unwrap();

    assert_eq!(
        printed.split_whitespace().next(),
        Some(
            super::patch_id(&repo, &commit)
                .unwrap()
                .to_string()
                .as_str()
        )
    );
}

#[test]
fn a_move_another_follow_already_wrote_is_neither_written_nor_recorded_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    let written_on = "a".repeat(40);
    let id = store
        .write(|tx| {
            let review = crate::reviewdb::reviews::ensure_active(tx, Path::new("/repo"), 0)?;
            crate::reviewdb::threads::insert(
                tx,
                &review,
                crate::reviewdb::threads::NewThread {
                    whole_file: false,
                    text: "why four?".into(),
                    anchor: Some(crate::types::Anchor {
                        commit_oid: written_on.clone(),
                        file_path: "a.txt".into(),
                        source: crate::types::Source::Diff,
                        side: crate::types::Side::New,
                        start_line: 4,
                        end_line: 4,
                    }),
                    commit_oid: None,
                    content_pin: None,
                    cached_excerpt: None,
                    delivery: crate::types::Delivery::Send,
                },
                0,
            )
        })
        .unwrap();
    let decided = [Move {
        id: id.clone(),
        from_oid: written_on,
        from: Some((4, 4)),
        to_oid: "b".repeat(40),
        to: Some((5, 5)),
        code_changed: false,
    }];

    let first = store.write(|tx| apply(tx, &decided, 1)).unwrap();
    let second = store.write(|tx| apply(tx, &decided, 2)).unwrap();

    let recorded: i64 = store
        .read(|conn| {
            conn.query_row(
                "SELECT count(*) FROM thread_follows WHERE thread_id = ?1",
                [&id],
                |row| row.get(0),
            )
            .map_err(super::sqlite_error)
        })
        .unwrap();
    assert_eq!((first, second, recorded), (1, 0, 1));
}
