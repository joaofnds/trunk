use crate::common::context::TestContext;
use crate::fixtures::conflicts::conflicted_file_txt;

#[test]
fn edited_marker_lines_lose_only_their_own_revision_label() {
    let ctx = conflicted_file_txt();
    let path = ctx.repo_path().join("file.txt");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(path, text.replace("feature content", "locally typed")).unwrap();
    let sides = ctx.get_merge_sides("file.txt").unwrap();
    assert_eq!(sides.current_label.as_deref(), Some("main"));
    assert!(sides.incoming_label.is_none());
}

#[test]
fn incoming_merge_label_preserves_an_apostrophe_in_the_branch_name() {
    let ctx = conflicted_file_txt();
    let repo = ctx.repo();
    let incoming = repo
        .find_reference("refs/heads/feature")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    repo.branch("dev's-feature", &incoming, false).unwrap();
    std::fs::write(
        repo.path().join("MERGE_MSG"),
        "Merge branch 'dev's-feature' into release'\n",
    )
    .unwrap();
    assert_eq!(
        ctx.get_merge_sides("file.txt")
            .unwrap()
            .incoming_label
            .as_deref(),
        Some("dev's-feature")
    );
}

#[test]
fn merge_side_labels_name_the_revisions_that_supply_the_file() {
    let ctx = conflicted_file_txt();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge branch 'feature'\n").unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(sides.current_label.as_deref(), Some("main"));
    assert_eq!(sides.incoming_label.as_deref(), Some("feature"));
}

#[test]
fn merge_side_label_uses_the_merge_commit_when_a_named_ref_has_moved() {
    let ctx = conflicted_file_txt();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge branch 'feature'\n").unwrap();
    let incoming = repo
        .find_reference("refs/heads/feature")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let abbreviated = incoming.as_object().short_id().unwrap();
    repo.reference(
        "refs/heads/feature",
        repo.head().unwrap().target().unwrap(),
        true,
        "moved",
    )
    .unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(
        sides.incoming_label.as_deref(),
        Some(abbreviated.as_str().unwrap())
    );
}

#[test]
fn a_rebase_names_the_detached_target_and_the_replayed_commit() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Base")
        .with_branch("topic")
        .checkout("topic")
        .with_file("file.txt", "replayed")
        .with_commit("Topic")
        .checkout("main")
        .with_file("file.txt", "target")
        .with_commit("Target")
        .checkout("topic")
        .build();
    let repo = ctx.repo();
    let short = |name| {
        repo.revparse_single(name)
            .unwrap()
            .short_id()
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    };
    let current = short("refs/heads/main");
    let incoming = format!("Replaying {}", short("refs/heads/topic"));
    ctx.rebase_branch("main").unwrap();

    let sides = ctx.get_merge_sides("file.txt").unwrap();

    assert_eq!(sides.current_label, Some(current));
    assert_eq!(sides.incoming_label, Some(incoming));
}
