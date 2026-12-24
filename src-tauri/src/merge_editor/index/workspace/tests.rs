use crate::merge_editor::index::IndexWorkspace;

#[test]
fn failing_to_open_a_new_index_directory_removes_it() {
    let root = tempfile::tempdir().unwrap();
    let index = root.path().join("index");
    std::fs::write(&index, "").unwrap();
    assert!(
        std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone deny list,directory_inherit,only_inherit"])
            .arg(root.path())
            .status()
            .unwrap()
            .success()
    );

    assert!(super::Workspace::new(&index).is_err());

    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn serializing_the_index_follows_the_open_directory_across_a_rename() {
    let root = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(root.path()).unwrap();
    let file = std::path::Path::new("file");
    std::fs::write(root.path().join(file), "before").unwrap();
    let mut initial = repo.index().unwrap();
    initial.add_path(file).unwrap();
    initial.write().unwrap();
    let index_path = initial.path().unwrap().to_owned();
    let moved = repo.path().join("moved");
    let mut replacement = None;

    let update = |index: &mut git2::Index| {
        let workspace = std::fs::read_dir(repo.path())
            .unwrap()
            .flatten()
            .find(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("trunk-merge-index-")
            })
            .unwrap()
            .path();
        std::fs::rename(&workspace, &moved).unwrap();
        std::fs::create_dir(&workspace).unwrap();
        let replacement_index = workspace.join("index");
        std::fs::write(&replacement_index, "replacement").unwrap();
        replacement = Some(replacement_index);
        index.remove_path(file)?;
        Ok(())
    };
    IndexWorkspace::beside(&index_path)
        .unwrap()
        .publish(&repo, update)
        .unwrap();

    assert!(git2::Index::open(&index_path).unwrap().is_empty());
    assert_eq!(std::fs::read(replacement.unwrap()).unwrap(), b"replacement");
    assert!(!moved.exists());
}
