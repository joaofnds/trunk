use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};
use crate::setting;

/// Pairs of variable and value, a repeated variable's values in file order.
pub(super) type Settings = Vec<(String, String)>;

/// libgit2's own delete and rename find a branch's section by a pattern that also matches
/// every branch named under it, so deleting "feature" would take the upstream of
/// "feature.x" with it.
///
/// libgit2 rewrites the file once for each key, so a failure part way takes back the
/// changes made before it.
pub(super) struct SettingsEdit {
    config: git2::Config,
    made: Vec<Made>,
}

impl SettingsEdit {
    pub(super) fn apply<T>(
        repo: &git2::Repository,
        change: impl FnOnce(&mut Self) -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        let mut edit = Self {
            config: repo.config()?.open_level(git2::ConfigLevel::Local)?,
            made: Vec::new(),
        };
        change(&mut edit).map_err(|error| edit.take_back(error))
    }

    pub(super) fn clear(&mut self, name: &BranchName) -> Result<Settings, TrunkError> {
        let variables = self.variables_of(name)?;

        self.remove(name, variables)
    }

    pub(super) fn replace(
        &mut self,
        name: &BranchName,
        settings: &Settings,
    ) -> Result<(), TrunkError> {
        let mut variables = self.variables_of(name)?;
        variables.retain(|old| settings.iter().any(|(variable, _)| *variable == old.name));
        self.remove(name, variables)?;

        self.add(name, settings)
    }

    /// A setting written with no value means true, and one whose value is not text is
    /// removed without being handed back.
    ///
    /// libgit2 matches a value pattern against a setting with no value by reading a null
    /// pointer, so a variable that appears once goes by its exact name, and a repeated
    /// one that has an entry with no value is refused before anything changes.
    fn remove(
        &mut self,
        name: &BranchName,
        variables: Vec<Variable>,
    ) -> Result<Settings, TrunkError> {
        let prefix = prefix(name);
        if let Some(variable) = variables.iter().find(|v| v.entries > 1 && v.valueless) {
            return Err(TrunkError::new(
                Code::SettingsUnsupported,
                format!(
                    "{prefix}{} is set more than once and once with no value, which Trunk cannot change, so nothing was changed",
                    variable.name
                ),
            ));
        }

        let mut cleared = Vec::new();
        let mut outcome = Ok(());
        for variable in &variables {
            let key = format!("{prefix}{}", variable.name);
            outcome = if variable.entries == 1 {
                self.config.remove(&key)
            } else {
                self.config.remove_multivar(&key, ".*")
            };
            if outcome.is_err() {
                break;
            }

            cleared.push((key, variable.values.clone()));
        }
        self.made.push(Made::Cleared(cleared));
        outcome?;

        Ok(variables
            .into_iter()
            .flat_map(|variable| {
                let name = variable.name;
                variable
                    .values
                    .into_iter()
                    .map(move |value| (name.clone(), value))
            })
            .collect())
    }

    fn variables_of(&self, name: &BranchName) -> Result<Vec<Variable>, TrunkError> {
        let prefix = prefix(name);
        let mut variables: Vec<Variable> = Vec::new();
        let mut entries = self.config.entries(None)?;
        while let Some(entry) = entries.next() {
            let entry = entry?;
            let Some(name) = entry
                .name_bytes()
                .strip_prefix(prefix.as_bytes())
                .filter(|rest| !rest.contains(&b'.'))
                .and_then(|rest| std::str::from_utf8(rest).ok())
            else {
                continue;
            };

            if let Some(seen) = variables.iter_mut().find(|seen| seen.name == name) {
                seen.count(entry);
                continue;
            }

            let mut variable = Variable::named(name);
            variable.count(entry);
            variables.push(variable);
        }

        Ok(variables)
    }

    /// A pattern that matches only an empty value adds rather than replaces, so a
    /// repeated setting keeps every value.
    pub(super) fn add(&mut self, name: &BranchName, settings: &Settings) -> Result<(), TrunkError> {
        let mut added: Vec<String> = Vec::new();
        let mut outcome = Ok(());
        for (variable, value) in settings {
            let key = format!("{}{variable}", prefix(name));
            outcome = self.config.set_multivar(&key, "^$", value);
            if outcome.is_err() {
                break;
            }

            if !added.contains(&key) {
                added.push(key);
            }
        }
        self.made.push(Made::Added(added));

        Ok(outcome?)
    }

    fn take_back(mut self, error: TrunkError) -> TrunkError {
        let mut stuck = None;
        for made in std::mem::take(&mut self.made).into_iter().rev() {
            if let Err(error) = self.undo(made) {
                stuck.get_or_insert(error);
            }
        }

        match stuck {
            None => error,
            Some(undo_error) => TrunkError::new(
                error.code,
                format!(
                    "{}, and the branch settings it had changed could not all be put back: {}",
                    error.message,
                    undo_error.message()
                ),
            ),
        }
    }

    fn undo(&mut self, made: Made) -> Result<(), git2::Error> {
        match made {
            Made::Added(keys) => {
                for key in keys {
                    self.config.remove_multivar(&key, ".*")?;
                }
            }
            Made::Cleared(cleared) => {
                for (key, values) in cleared {
                    for value in values {
                        self.config.set_multivar(&key, "^$", &value)?;
                    }
                }
            }
        }

        Ok(())
    }
}

fn prefix(name: &BranchName) -> String {
    format!("branch.{name}.")
}

enum Made {
    Added(Vec<String>),
    Cleared(Vec<(String, Vec<String>)>),
}

struct Variable {
    name: String,
    entries: usize,
    valueless: bool,
    values: Vec<String>,
}

impl Variable {
    fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            entries: 0,
            valueless: false,
            values: Vec::new(),
        }
    }

    fn count(&mut self, entry: &git2::ConfigEntry<'_>) {
        self.entries += 1;
        self.valueless |= !entry.has_value();
        if let Ok(value) = setting::value_of(entry) {
            self.values.push(value.to_owned());
        }
    }
}
