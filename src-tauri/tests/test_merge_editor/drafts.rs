use trunk_git::error::Code;

use crate::fixtures::conflicts::conflicted_file_txt;

#[test]
fn a_marker_attribute_change_invalidates_picks_built_for_the_old_regions() {
    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    std::fs::write(
        ctx.repo_path().join(".gitattributes"),
        "file.txt conflict-marker-size=12\n",
    )
    .unwrap();

    assert_ne!(ctx.get_merge_sides("file.txt").unwrap().revision, revision);
    assert_eq!(
        ctx.save_merge_draft("file.txt", "draft", &revision)
            .unwrap_err()
            .code,
        Code::ConflictChanged
    );
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn manual_draft_preserves_the_index_and_new_working_bytes_if_the_file_changed() {
    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    let file = ctx.repo_path().join("file.txt");
    std::fs::write(&file, "external edit").unwrap();
    let err = ctx
        .save_merge_draft("file.txt", "my draft", &revision)
        .unwrap_err();
    assert_eq!(err.code, Code::ConflictChanged);
    assert_eq!(std::fs::read_to_string(file).unwrap(), "external edit");
    assert!(ctx.repo().index().unwrap().has_conflicts());
}

#[test]
fn manual_draft_is_refused_if_a_stage_changed_with_the_same_working_bytes() {
    let ctx = conflicted_file_txt();
    let revision = ctx.get_merge_sides("file.txt").unwrap().revision;
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    let path = std::path::Path::new("file.txt");
    let original = std::fs::read(ctx.repo_path().join(path)).unwrap();
    let oid = repo.blob(b"a different incoming side").unwrap();
    let previous = index.get_path(path, 3).unwrap();
    index
        .add(&git2::IndexEntry {
            id: oid,
            ..previous
        })
        .unwrap();
    index.write().unwrap();
    assert_eq!(
        ctx.save_merge_draft("file.txt", "draft", &revision)
            .unwrap_err()
            .code,
        Code::ConflictChanged
    );
    assert_eq!(std::fs::read(ctx.repo_path().join(path)).unwrap(), original);
    assert_eq!(repo.index().unwrap().get_path(path, 3).unwrap().id, oid);
}
