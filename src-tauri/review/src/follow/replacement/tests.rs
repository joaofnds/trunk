use trunk_git::test_repo::{commit_files, fixture, head_commit};

#[test]
fn the_patch_id_is_the_one_git_patch_id_stable_prints() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\ntwo\nthree\n"))]);
    commit_files(&repo, &[("a.txt", Some("zero\none\ntwo\nthree\nfour\n"))]);
    let commit = repo.find_commit(head_commit(&repo)).unwrap();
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
