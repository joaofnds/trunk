use git2::ConfigLevel;

use super::{TestRepository, git};

impl TestRepository {
    pub(crate) fn add_branch_settings(&self, branch: &str, settings: &[(&str, &str)]) {
        let config = self.repo().config().unwrap();
        let mut own = config.open_level(ConfigLevel::Local).unwrap();
        for (variable, value) in settings {
            own.set_multivar(&format!("branch.{branch}.{variable}"), "^$", value)
                .unwrap();
        }
    }

    /// Read through git itself, which takes everything between the first and the last dot
    /// for the branch, rather than through libgit2 as the code under test does.
    pub(crate) fn branch_settings(&self, branch: &str) -> Vec<(String, String)> {
        git(self.repo_path(), &["config", "--local", "--list"])
            .lines()
            .filter_map(|line| {
                let (name, value) = line.split_once('=').unwrap_or((line, "true"));
                let (section, variable) = name.rsplit_once('.')?;
                let named = section.strip_prefix("branch.")?;

                (named == branch).then(|| (variable.to_owned(), value.to_owned()))
            })
            .collect()
    }
}

pub(crate) fn settings<const N: usize>(settings: [(&str, &str); N]) -> [(String, String); N] {
    settings.map(|(variable, value)| (variable.to_owned(), value.to_owned()))
}
