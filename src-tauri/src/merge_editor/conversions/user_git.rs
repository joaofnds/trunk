use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{ErrorKind, Seek, Write};
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use trunk_git::error::{Code, TrunkError};

use super::{ATTRIBUTES, CleanConversions, DRIVER};
use crate::merge_editor::index::stage_error;
use crate::user_git::UserGit;

const DEADLINE: Duration = Duration::from_secs(30);
const TIMED_OUT: &str = "Reading Git conversion attributes timed out.";

/// The conversion inputs of `paths` as the user's git reads them.
pub(super) fn read(
    repo: &git2::Repository,
    index: &Path,
    paths: &[&str],
) -> Result<CleanConversions, TrunkError> {
    let mut states = AttributeStates::new(repo, index, paths);
    let (attributes, config) = ask_git(repo, index, paths)?;
    let settings = last_settings(&config);
    let mut read = CleanConversions {
        core: settings
            .iter()
            .filter(|(key, _)| key.starts_with(b"core."))
            .map(|(_, entry)| entry.to_vec())
            .collect(),
        paths: paths
            .iter()
            .map(|path| (path.as_bytes().to_vec(), Vec::new()))
            .collect(),
    };

    for AttributeRecord { path, name, value } in attribute_records(&attributes)? {
        let Some(&attribute) = ATTRIBUTES.iter().find(|a| a.as_bytes() == name) else {
            continue;
        };
        let is_state = match State::printed_as(value) {
            Some(state) => states.has(path, attribute, state)?,
            None => false,
        };

        let rules = read.paths.entry(path.to_vec()).or_default();
        let kind = if is_state { b':' } else { b'=' };
        rules.push([name, &[kind], value].concat());
        if attribute == "filter" && !is_state {
            rules.extend(driver_settings(&settings, value));
        }
    }

    // Git may enumerate attributes in a different order after an unrelated edit.
    for rules in read.paths.values_mut() {
        rules.sort();
    }

    Ok(read)
}

/// Git's own attributes for `paths`, and the conversion settings it reads.
fn ask_git(
    repo: &git2::Repository,
    index: &Path,
    paths: &[&str],
) -> Result<(Vec<u8>, Vec<u8>), TrunkError> {
    let mut names = tempfile::tempfile().map_err(stage_error)?;
    for path in paths {
        names
            .write_all(path.as_bytes())
            .and_then(|()| names.write_all(&[0]))
            .map_err(stage_error)?;
    }
    names.rewind().map_err(stage_error)?;

    let mut attributes = path_git(repo, index)?;
    attributes
        .args(["check-attr", "-z", "--all", "--stdin"])
        .stdin(names.into());
    let mut config = path_git(repo, index)?;
    config.args(["config", "--null", "--get-regexp",
        r"^(core\.(autocrlf|eol|safecrlf|checkroundtripencoding)|filter\..*\.(clean|process|required))$"]);

    let (attributes, config) = tauri::async_runtime::block_on(async {
        tokio::try_join!(
            output_within(DEADLINE, attributes, TIMED_OUT),
            output_within(DEADLINE, config, TIMED_OUT)
        )
    })?;
    if !attributes.status.success() {
        return Err(stage_error("Git could not read the conversion attributes."));
    }

    // --get-regexp exits 1 when none of the keys are configured.
    if !config.status.success() && config.status.code() != Some(1) {
        return Err(stage_error("Git could not read the conversion settings."));
    }

    Ok((attributes.stdout, config.stdout))
}

/// Each configured key's last entry, which is the one that wins. An entry keeps its key,
/// so a key with no value, which means true, stays apart from one with an empty value.
fn last_settings(config: &[u8]) -> BTreeMap<&[u8], &[u8]> {
    config
        .split(|&b| b == 0)
        .filter(|entry| !entry.is_empty())
        .map(|entry| (entry.split(|&b| b == b'\n').next().unwrap_or(entry), entry))
        .collect()
}

struct AttributeRecord<'a> {
    path: &'a [u8],
    name: &'a [u8],
    value: &'a [u8],
}

fn attribute_records(output: &[u8]) -> Result<Vec<AttributeRecord<'_>>, TrunkError> {
    let mut fields = output.split(|&b| b == 0);
    let mut records = Vec::new();
    while let Some(path) = fields.next().filter(|path| !path.is_empty()) {
        let name = fields
            .next()
            .ok_or_else(|| stage_error("Incomplete Git attributes."))?;
        let value = fields
            .next()
            .ok_or_else(|| stage_error("Missing Git attribute value."))?;
        records.push(AttributeRecord { path, name, value });
    }

    Ok(records)
}

fn driver_settings(settings: &BTreeMap<&[u8], &[u8]>, driver: &[u8]) -> Vec<Vec<u8>> {
    DRIVER
        .iter()
        .filter_map(|option| {
            let key = [b"filter.", driver, b".", option.as_bytes()].concat();
            settings.get(key.as_slice()).map(|entry| entry.to_vec())
        })
        .collect()
}

/// A state an attribute can be in, which `check-attr` prints as it prints the string of
/// the same letters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum State {
    Set,
    Unset,
}

impl State {
    const fn printed_as(value: &[u8]) -> Option<Self> {
        match value {
            b"set" => Some(Self::Set),
            b"unset" => Some(Self::Unset),
            _ => None,
        }
    }

    /// What a pathspec writes before the attribute to match this state.
    const fn sign(self) -> &'static str {
        match self {
            Self::Set => "",
            Self::Unset => "-",
        }
    }
}

/// Which conflicted paths have an attribute in a state. A pathspec tells a state from a
/// string, so each attribute and state is asked for once.
struct AttributeStates<'a> {
    repo: &'a git2::Repository,
    index: &'a Path,
    /// The one path asked about, or empty to ask about every conflicted path.
    file: &'a str,
    deadline: Instant,
    known: HashMap<(&'static str, State), HashSet<Vec<u8>>>,
}

impl<'a> AttributeStates<'a> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the deadline is for the git processes started below"
    )]
    fn new(repo: &'a git2::Repository, index: &'a Path, paths: &[&'a str]) -> Self {
        Self {
            repo,
            index,
            file: if let [path] = paths { path } else { "" },
            deadline: Instant::now() + DEADLINE,
            known: HashMap::new(),
        }
    }

    fn has(
        &mut self,
        path: &[u8],
        attribute: &'static str,
        state: State,
    ) -> Result<bool, TrunkError> {
        if let Some(paths) = self.known.get(&(attribute, state)) {
            return Ok(paths.contains(path));
        }

        let paths = self.ask(attribute, state)?;
        let has = paths.contains(path);
        self.known.insert((attribute, state), paths);

        Ok(has)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the deadline is for the git process started below"
    )]
    fn ask(&self, attribute: &str, state: State) -> Result<HashSet<Vec<u8>>, TrunkError> {
        let remaining = self
            .deadline
            .checked_duration_since(Instant::now())
            .ok_or_else(|| stage_error(TIMED_OUT))?;
        let pathspec = format!(
            ":(top,literal,attr:{}{attribute}){}",
            state.sign(),
            self.file
        );
        let mut git = path_git(self.repo, self.index)?;
        git.env("GIT_LITERAL_PATHSPECS", "0").args([
            "ls-files",
            "-z",
            "--unmerged",
            "--",
            &pathspec,
        ]);

        let output = tauri::async_runtime::block_on(output_within(remaining, git, TIMED_OUT))?;
        if !output.status.success() {
            return Err(stage_error(
                "Git could not distinguish the conversion attributes.",
            ));
        }

        unmerged_paths(&output.stdout)
    }
}

/// The paths of what `ls-files --unmerged` printed, each after a mode, an id, a stage and
/// a tab. A path can hold further tabs and line breaks, and a NUL ends it.
fn unmerged_paths(listing: &[u8]) -> Result<HashSet<Vec<u8>>, TrunkError> {
    listing
        .split(|&byte| byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let tab = record
                .iter()
                .position(|&byte| byte == b'\t')
                .ok_or_else(|| stage_error("Incomplete unmerged entry from Git."))?;

            Ok(record[tab + 1..].to_vec())
        })
        .collect()
}

fn path_git(repo: &git2::Repository, index: &Path) -> Result<UserGit, TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::NoWorkdir, "Bare repository"))?;
    let mut git = UserGit::in_dir(workdir);
    git.env("GIT_DIR", repo.path())
        .env("GIT_WORK_TREE", workdir)
        .env("GIT_INDEX_FILE", index);

    Ok(git)
}

/// What `git` printed, unless it runs past `deadline`, which stops it and fails with
/// `timed_out`.
async fn output_within(
    deadline: Duration,
    git: UserGit,
    timed_out: &str,
) -> Result<Output, TrunkError> {
    git.spawn()
        .map_err(stage_error)?
        .wait_bounded(deadline)
        .await
        .map_err(|error| match error.kind() {
            ErrorKind::TimedOut => stage_error(timed_out),
            _ => stage_error(error),
        })
}
