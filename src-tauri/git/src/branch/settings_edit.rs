use crate::branch_name::BranchName;
use crate::error::{Code, TrunkError};

/// A branch's own settings, `branch.<name>.<variable>` in the repository's config, as
/// (variable, value), a repeated variable's values in file order. Its upstream lives here.
pub(super) type Settings = Vec<(String, String)>;

/// Changes to branches' settings in the repository's own config. libgit2 rewrites the
/// file once for each key, so every change is recorded, and a failure part way takes
/// back the ones made before it.
///
/// git keeps a branch's settings under `branch.<name>.`, and a branch name may hold
/// dots. libgit2's own delete and rename find that section by a pattern that also
/// matches every branch named under it, so deleting "feature" would take the upstream
/// of "feature.x" with it. A caller moves only the ref through libgit2, and the
/// settings are changed here, one exact name at a time.
pub(super) struct SettingsEdit {
    config: git2::Config,
    made: Vec<Made>,
}

impl SettingsEdit {
    /// Run `change`, and take back every settings change it made when it fails.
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

    /// Remove every setting of branch `name`, handing back the ones a later write can
    /// put back.
    pub(super) fn clear(&mut self, name: &BranchName) -> Result<Settings, TrunkError> {
        let variables = self.variables_of(name)?;

        self.remove(name, variables)
    }

    /// Set each variable `settings` names to the values given there and nothing else,
    /// leaving branch `name`'s other settings as they are.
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

    /// Remove `variables` of branch `name`. A setting written with no value means true,
    /// and one whose value is not text is removed without being handed back.
    ///
    /// libgit2 matches a value pattern against a setting with no value by reading a
    /// null pointer, so a variable that appears once goes by its exact name, and a
    /// repeated one that has an entry with no value is refused before anything changes.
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
        let outcome = variables.iter().try_for_each(|variable| {
            let key = format!("{prefix}{}", variable.name);
            if variable.entries == 1 {
                self.config.remove(&key)?;
            } else {
                self.config.remove_multivar(&key, ".*")?;
            }
            cleared.push((key, variable.values.clone()));

            Ok::<_, git2::Error>(())
        });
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

    /// The variables set for branch `name`, in the order the file first names them.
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

            let index = variables
                .iter()
                .position(|seen| seen.name == name)
                .unwrap_or_else(|| {
                    variables.push(Variable::named(name));
                    variables.len() - 1
                });
            variables[index].count(entry);
        }

        Ok(variables)
    }

    /// Add each of `settings` under `branch.<name>.`. A pattern that matches only an
    /// empty value adds rather than replaces, so a repeated setting keeps every value.
    pub(super) fn add(&mut self, name: &BranchName, settings: &Settings) -> Result<(), TrunkError> {
        let mut added: Vec<String> = Vec::new();
        let outcome =
            settings
                .iter()
                .try_for_each(|(variable, value)| -> Result<(), git2::Error> {
                    let key = format!("{}{variable}", prefix(name));
                    self.config.set_multivar(&key, "^$", value)?;
                    if !added.contains(&key) {
                        added.push(key);
                    }
                    Ok(())
                });
        self.made.push(Made::Added(added));
        Ok(outcome?)
    }

    /// Take back every change, latest first, and hand back `error`, saying so when a
    /// change would not come back.
    fn take_back(mut self, error: TrunkError) -> TrunkError {
        let mut stuck = None;
        for made in std::mem::take(&mut self.made).into_iter().rev() {
            let undone = match made {
                Made::Added(keys) => keys
                    .iter()
                    .try_for_each(|key| self.config.remove_multivar(key, ".*")),
                Made::Cleared(cleared) => cleared.iter().try_for_each(|(key, values)| {
                    values
                        .iter()
                        .try_for_each(|value| self.config.set_multivar(key, "^$", value))
                }),
            };
            if let Err(e) = undone {
                stuck.get_or_insert(e);
            }
        }
        match stuck {
            None => error,
            Some(e) => TrunkError::new(
                error.code,
                format!(
                    "{}, and the branch settings it had changed could not all be put back: {}",
                    error.message,
                    e.message()
                ),
            ),
        }
    }
}

fn prefix(name: &BranchName) -> String {
    format!("branch.{name}.")
}

enum Made {
    /// The keys `add` wrote, each once.
    Added(Vec<String>),
    /// The keys `clear` removed, each with its values, in file order.
    Cleared(Vec<(String, Vec<String>)>),
}

/// One variable of a branch's settings, as it stands before a change.
struct Variable {
    name: String,
    /// How many times the config sets it, the settings `values` leaves out included.
    entries: usize,
    /// Whether one of them is written with no value.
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
        if !entry.has_value() {
            self.valueless = true;
            self.values.push("true".to_owned());
        } else if let Ok(value) = std::str::from_utf8(entry.value_bytes()) {
            self.values.push(value.to_owned());
        }
    }
}
