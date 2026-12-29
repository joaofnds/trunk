use std::path::{Path, PathBuf};
use std::process::Command;

use trunk_fixtures::repo::{Identity, Signature};

use crate::verbs::{Build, remote_path};

pub(crate) struct GitCli {
    dir: PathBuf,
}

impl GitCli {
    pub(crate) fn init(dir: &Path, initial_branch: &str, identity: Identity) -> Self {
        std::fs::create_dir_all(dir).unwrap();
        let cli = Self {
            dir: dir.to_path_buf(),
        };
        cli.git(&["init", "-q", "-b", initial_branch], None);
        cli.git(&["config", "user.name", identity.name], None);
        cli.git(&["config", "user.email", identity.email], None);
        cli.git(&["config", "commit.gpgsign", "false"], None);

        cli
    }

    /// The operator's shell may carry `GIT_DIR`, `GIT_WORK_TREE` or injected config; any of
    /// them would point these commands at a foreign repository or change their bytes.
    fn git(&self, args: &[&str], dates: Option<(Signature, Signature)>) {
        let status = self.git_with(args, dates);
        assert!(status.success(), "git {args:?} failed");
    }

    fn git_status(&self, args: &[&str]) -> std::process::ExitStatus {
        self.git_with(args, None)
    }

    fn git_with(
        &self,
        args: &[&str],
        dates: Option<(Signature, Signature)>,
    ) -> std::process::ExitStatus {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .env_remove("GIT_CONFIG_COUNT")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        if let Some((author, committer)) = dates {
            command
                .env("GIT_AUTHOR_NAME", author.identity().name)
                .env("GIT_AUTHOR_EMAIL", author.identity().email)
                .env("GIT_AUTHOR_DATE", format!("@{} +0000", author.secs()))
                .env("GIT_COMMITTER_NAME", committer.identity().name)
                .env("GIT_COMMITTER_EMAIL", committer.identity().email)
                .env("GIT_COMMITTER_DATE", format!("@{} +0000", committer.secs()));
        }
        let output = command.output().expect("run git");
        if !output.status.success() {
            eprintln!("git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        }

        output.status
    }
}

impl Build for GitCli {
    fn write(&mut self, path: &str, content: &str) {
        let path = self.dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    fn add_all(&mut self) {
        self.git(&["add", "-A"], None);
    }
    fn add(&mut self, paths: &[&str]) {
        let mut args = vec!["add", "--"];
        args.extend(paths);
        self.git(&args, None);
    }
    fn commit(&mut self, signature: Signature, message: &str) {
        self.git(
            &["commit", "-q", "-m", message],
            Some((signature, signature)),
        );
    }
    fn commit_split(&mut self, author: Signature, committer: Signature, message: &str) {
        self.git(&["commit", "-q", "-m", message], Some((author, committer)));
    }
    fn branch(&mut self, name: &str) {
        self.git(&["branch", name], None);
    }
    fn branch_at(&mut self, name: &str, revspec: &str) {
        self.git(&["branch", name, revspec], None);
    }
    fn checkout(&mut self, branch: &str) {
        self.git(&["checkout", "-q", branch], None);
    }
    fn merge(&mut self, signature: Signature, message: &str, heads: &[&str]) {
        let mut args = vec!["merge", "-q", "--no-ff", "-m", message];
        args.extend(heads);
        self.git(&args, Some((signature, signature)));
    }
    fn tag(&mut self, name: &str, revspec: &str) {
        self.git(&["tag", name, revspec], None);
    }
    fn tag_annotated(&mut self, name: &str, signature: Signature, message: &str) {
        self.git(
            &["tag", "-a", name, "-m", message],
            Some((signature, signature)),
        );
    }
    fn stash(&mut self, signature: Signature, message: &str) {
        self.git(
            &["stash", "push", "-q", "-m", message],
            Some((signature, signature)),
        );
    }
    fn stash_with_untracked(&mut self, signature: Signature, message: &str) {
        self.git(
            &["stash", "push", "-q", "-u", "-m", message],
            Some((signature, signature)),
        );
    }
    fn checkout_detached(&mut self, revspec: &str) {
        self.git(&["checkout", "-q", "--detach", revspec], None);
    }
    fn gitlink(&mut self, path: &str, oid: &str) {
        let entry = format!("160000,{oid},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &entry], None);
    }
    fn checkout_orphan(&mut self, name: &str) {
        self.git(&["checkout", "-q", "--orphan", name], None);
        self.git(&["rm", "-rqf", "."], None);
    }
    fn rename_branch(&mut self, old: &str, new: &str) {
        self.git(&["branch", "-M", old, new], None);
    }
    fn delete_branch(&mut self, name: &str) {
        self.git(&["branch", "-q", "-D", name], None);
    }
    fn rm(&mut self, path: &str) {
        self.git(&["rm", "-q", "--", path], None);
    }
    fn mv(&mut self, from: &str, to: &str) {
        self.git(&["mv", "--", from, to], None);
    }
    fn merge_ff(&mut self, branch: &str) {
        self.git(&["merge", "-q", branch], None);
    }
    fn reset_hard(&mut self, revspec: &str) {
        self.git(&["reset", "-q", "--hard", revspec], None);
    }
    fn remote(&mut self, name: &str) {
        let bare = remote_path(&self.dir, name);
        std::fs::create_dir_all(&bare).unwrap();
        let bare = bare.to_str().unwrap().to_owned();

        self.git(&["init", "-q", "--bare", &bare], None);
        self.git(&["remote", "add", name, &bare], None);
    }
    fn push(&mut self, remote: &str, branch: &str) {
        self.git(&["push", "-q", remote, branch], None);
    }
    fn push_tracking(&mut self, remote: &str, branch: &str) {
        self.git(&["push", "-q", "-u", remote, branch], None);
    }
    fn fetch(&mut self, remote: &str) {
        self.git(&["fetch", "-q", remote], None);
    }
    fn clone_bare(&mut self, name: &str) {
        let bare = remote_path(&self.dir, name);
        let bare = bare.to_str().unwrap().to_owned();
        let source = self.dir.to_str().unwrap().to_owned();
        self.git(&["clone", "-q", "--bare", &source, &bare], None);
    }
    fn remote_existing(&mut self, name: &str) {
        let bare = remote_path(&self.dir, name);
        let bare = bare.to_str().unwrap().to_owned();
        self.git(&["remote", "add", name, &bare], None);
    }
    fn config(&mut self, key: &str, value: &str) {
        self.git(&["config", key, value], None);
    }
    fn merge_stopped(&mut self, message: Option<&str>, branch: &str) {
        let mut args = vec!["merge", "-q"];
        if let Some(message) = message {
            args.extend(["--no-ff", "-m", message]);
        }
        args.push(branch);

        let status = self.git_status(&args);
        assert!(!status.success(), "git merge {branch} did not stop");
    }
    fn merge_no_commit(&mut self, branch: &str) {
        self.git(&["merge", "-q", "--no-commit", "--no-ff", branch], None);
    }
    fn recheckout_diff3(&mut self, path: &str) {
        self.git(&["checkout", "-m", "--", path], None);
        self.git(&["add", "--", path], None);
        self.git(&["reset", "-q", "--", path], None);
    }
}
