use git2::Repository;

use super::*;
use crate::status::worktree_dirty;

#[test]
fn builder_merges_onto_the_commit_just_before_it() {
    let directory = RepositoryBuilder::new()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("README.md", "hello again")
        .with_commit("Main work")
        .merge("feature")
        .build();

    let repo = opened(&directory);
    let merge = repo.head().unwrap().peel_to_commit().unwrap();
    let parents: Vec<String> = merge
        .parents()
        .map(|parent| parent.message().unwrap().to_owned())
        .collect();
    assert_eq!(parents, ["Main work", "Feature work"]);
}

fn commit_times(directory: &TempDir) -> Vec<i64> {
    let repo = opened(directory);
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    let mut times: Vec<i64> = walk
        .map(|oid| repo.find_commit(oid.unwrap()).unwrap().time().seconds())
        .collect();
    times.reverse();
    times
}

#[test]
fn builder_pins_the_commit_timestamps_the_caller_chose() {
    let directory = RepositoryBuilder::new()
        .with_file("a.txt", "a")
        .with_commit_at("First", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit_at("Second", 1_700_086_400)
        .build();

    assert_eq!(commit_times(&directory), vec![1_700_000_000, 1_700_086_400]);
}

#[test]
fn a_pinned_commit_leaves_day_spacing_untouched() {
    let pinned = RepositoryBuilder::new()
        .with_file("a.txt", "a")
        .with_commit_at("Pinned", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit("Spaced")
        .build();
    let spaced = RepositoryBuilder::new()
        .with_file("b.txt", "b")
        .with_commit("Spaced")
        .build();

    assert_eq!(commit_times(&pinned)[1], commit_times(&spaced)[0]);
}

fn every_seed_step(builder: &mut RepositoryBuilder) -> &mut RepositoryBuilder {
    builder
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("README.md", "hello again")
        .with_commit("Main work")
        .merge("feature")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_stash(Some("parked"))
}

fn loose_object_dirs(directory: &TempDir) -> Vec<String> {
    std::fs::read_dir(directory.path().join(".git/objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.len() == 2 && name.chars().all(|c| c.is_ascii_hexdigit()))
        .collect()
}

fn pack_files(directory: &TempDir) -> usize {
    std::fs::read_dir(directory.path().join(".git/objects/pack"))
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().extension() == Some("pack".as_ref()))
        .count()
}

fn ref_targets(directory: &TempDir) -> Vec<(String, git2::Oid)> {
    let repo = opened(directory);
    let mut targets: Vec<(String, git2::Oid)> = repo
        .references()
        .unwrap()
        .map(|reference| {
            let reference = reference.unwrap();
            (
                reference.name().unwrap().to_string(),
                reference.target().unwrap(),
            )
        })
        .collect();
    targets.sort();
    targets
}

#[test]
fn a_packed_build_writes_one_pack_and_no_loose_object() {
    let directory = every_seed_step(RepositoryBuilder::new().packed()).build();

    assert_eq!(loose_object_dirs(&directory), Vec::<String>::new());
    assert_eq!(pack_files(&directory), 1);
}

#[test]
fn a_packed_build_reads_back_every_object_its_refs_reach() {
    let directory = every_seed_step(RepositoryBuilder::new().packed()).build();
    let repo = opened(&directory);
    let mut walk = repo.revwalk().unwrap();
    walk.push_glob("*").unwrap();

    let mut entries = 0;
    for oid in walk {
        let tree = repo.find_commit(oid.unwrap()).unwrap().tree().unwrap();
        tree.walk(git2::TreeWalkMode::PreOrder, |_, entry| {
            repo.find_object(entry.id(), None).unwrap();
            entries += 1;
            git2::TreeWalkResult::Ok
        })
        .unwrap();
    }

    assert!(entries > 0, "the walk reached no tree entry");
}

#[test]
fn a_packed_build_leaves_every_blob_the_index_names() {
    let directory = every_seed_step(RepositoryBuilder::new().packed()).build();
    let repo = opened(&directory);

    let missing: Vec<String> = repo
        .index()
        .unwrap()
        .iter()
        .filter(|entry| repo.find_blob(entry.id).is_err())
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect();

    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn a_packed_build_produces_the_history_a_loose_build_does() {
    let loose = every_seed_step(&mut RepositoryBuilder::new()).build();
    let packed = every_seed_step(RepositoryBuilder::new().packed()).build();

    assert_eq!(ref_targets(&packed), ref_targets(&loose));
}

#[test]
fn a_packed_build_leaves_the_index_matching_its_last_commit() {
    let directory = RepositoryBuilder::new()
        .packed()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    assert!(!worktree_dirty(&opened(&directory)));
}

#[test]
fn a_packed_build_with_no_commits_succeeds() {
    let directory = RepositoryBuilder::new().packed().build();

    assert!(opened(&directory).head().is_err(), "expected no HEAD");
}

#[test]
fn a_packed_build_holds_a_conflict_between_committed_versions() {
    let directory = RepositoryBuilder::new()
        .packed()
        .with_a_conflict_over("notes.txt")
        .build();

    let index = opened(&directory).index().unwrap();
    let conflicted: Vec<_> = index
        .conflicts()
        .unwrap()
        .map(|conflict| conflict.unwrap().our.unwrap().path)
        .collect();
    assert_eq!(conflicted, [b"notes.txt"]);
}

#[test]
#[should_panic(expected = "the index names merged.txt, which no commit reaches")]
fn a_packed_build_refuses_a_merge_that_left_new_content_in_the_index() {
    let _refused: TempDir = RepositoryBuilder::new()
        .packed()
        .with_file("merged.txt", "top\n\n\n\nbottom\n")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("merged.txt", "top\n\n\n\ntheirs\n")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("merged.txt", "ours\n\n\n\nbottom\n")
        .with_commit("Main work")
        .with_conflict("feature")
        .build();
}

fn opened(directory: &TempDir) -> Repository {
    Repository::open(directory.path()).unwrap()
}
