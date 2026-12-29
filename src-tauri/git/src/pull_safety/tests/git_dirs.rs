pub(super) fn git_dir_with(entries: &[&str]) -> (tempfile::TempDir, git2::Repository) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    for entry in entries {
        let path = repo.path().join(entry);
        if entry.ends_with("_HEAD") || entry.ends_with("AUTOSTASH") {
            std::fs::write(path, "0000000000000000000000000000000000000000\n").unwrap();
        } else {
            std::fs::create_dir(path).unwrap();
        }
    }

    (dir, repo)
}
