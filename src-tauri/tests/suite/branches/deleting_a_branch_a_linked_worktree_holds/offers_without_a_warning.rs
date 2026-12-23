use super::*;

fn assert_offered(ctx: &TestContext, path: &std::path::Path) {
    assert_eq!(
        ctx.branch_hold("wt-branch").unwrap(),
        BranchHold::Offer {
            name: "wt".into(),
            path: path.display().to_string(),
        }
    );
}

#[test]
fn when_the_gitfiles_are_relative() {
    let ctx = repo_with_branch("wt-branch");
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    let admin = admin_dir(&ctx, "wt").canonicalize().unwrap();
    std::fs::write(
        admin.join("gitdir"),
        format!("{}\n", relative(&admin, &path.join(".git")).display()),
    )
    .unwrap();
    std::fs::write(
        path.join(".git"),
        format!("gitdir: {}\n", relative(&path, &admin).display()),
    )
    .unwrap();

    assert_offered(&ctx, &path);
    ctx.delete_branch_removing("wt-branch", &removal("wt", &path, false))
        .unwrap();
    assert!(!path.exists());
}

#[test]
fn when_a_clean_worktree_is_sparse() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_file("out/left.txt", "outside the cone")
        .with_commit("Initial commit")
        .build();
    ctx.create_branch("wt-branch", None).unwrap();
    ctx.checkout_branch("main").unwrap();
    let path = ctx.add_linked_worktree("wt", "wt-branch");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&path)
            .output()
            .unwrap()
    };
    let sparse = git(&["sparse-checkout", "set", "keep"]);
    assert!(sparse.status.success(), "{sparse:?}");
    let listed = String::from_utf8(git(&["ls-files", "-t"]).stdout).unwrap();
    assert!(listed.contains("S out/left.txt"), "{listed}");

    assert_offered(&ctx, &path);
}

/// `to` relative to directory `from`, both absolute and canonical.
fn relative(from: &std::path::Path, to: &std::path::Path) -> std::path::PathBuf {
    let from: Vec<_> = from.components().collect();
    let to: Vec<_> = to.components().collect();
    let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut path = std::path::PathBuf::new();
    for _ in shared..from.len() {
        path.push("..");
    }
    for component in &to[shared..] {
        path.push(component);
    }
    path
}
