use crate::common::context::TestContext;

pub(crate) fn set_branch_config(ctx: &TestContext, branch: &str, entries: &[(&str, &str)]) {
    let mut config = ctx
        .repo()
        .config()
        .unwrap()
        .open_level(git2::ConfigLevel::Local)
        .unwrap();
    for (variable, value) in entries {
        config
            .set_multivar(&format!("branch.{branch}.{variable}"), "^$", value)
            .unwrap();
    }
}

// Read through git itself, which places a variable in the subsection between the
// first and the last dot, rather than through libgit2 as the code under test does.
pub(crate) fn branch_config(ctx: &TestContext, branch: &str) -> Vec<(String, String)> {
    let output = std::process::Command::new("git")
        .args(["config", "--local", "--list"])
        .current_dir(ctx.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "git config --list failed");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('=').unwrap_or((line, "true"));
            let (section_and_subsection, variable) = name.rsplit_once('.')?;
            let subsection = section_and_subsection.strip_prefix("branch.")?;
            (subsection == branch).then(|| (variable.to_owned(), value.to_owned()))
        })
        .collect()
}

pub(crate) fn append_config(ctx: &TestContext, text: &str) {
    use std::io::Write;
    let path = std::path::Path::new(ctx.path()).join(".git").join("config");
    let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

pub(crate) fn owned((variable, value): (&str, &str)) -> (String, String) {
    (variable.to_owned(), value.to_owned())
}
