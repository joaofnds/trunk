use std::io::ErrorKind;
use std::path::Path;

use git2::{ObjectType, Oid, Repository};
use trunk_git::error::{Code, TrunkError};

use super::ROOT_LIST;
use crate::user_git::{UserConfig, UserGit, refusal};

/// Everything outside the commits themselves that decides whom git credits: the
/// configuration, the ignore lists, the mailmaps and where the history is cut short.
/// Two equal values of one repository blame a file at a commit alike.
#[derive(PartialEq, Eq)]
pub(super) struct BlameSettings {
    config: UserConfig,
    files: Vec<Content>,
    mailmap_blob: Option<Oid>,
}

/// The id of a file's bytes, or why it cannot be read, which git answers in its own
/// way.
type Content = Result<Oid, ErrorKind>;

/// The configuration a blame of committed text reads.
const READ_BY_BLAME: &str = r"^(blame|core|diff|i18n|mailmap)\.";

/// The settings whose values name files a blame reads.
const NAMING_FILES: [&str; 2] = ["blame.ignorerevsfile", "mailmap.file"];

impl BlameSettings {
    /// # Errors
    ///
    /// When the repository at `dir` will not open or git cannot read its configuration.
    pub(super) fn read(dir: &Path) -> Result<Self, TrunkError> {
        let repo = Repository::open(dir)?;
        let config = UserConfig::read(dir, READ_BY_BLAME, Code::BlameError)?;
        let root = repo.workdir().unwrap_or_else(|| repo.path());

        let mut files = vec![
            content(&repo.commondir().join("shallow")),
            content(&repo.commondir().join("info/grafts")),
            content(&root.join(ROOT_LIST)),
            content(&root.join(".mailmap")),
        ];
        for name in NAMING_FILES {
            if config.is_set(name) {
                files.extend(
                    paths(dir, name)?
                        .iter()
                        .map(|path| content(&root.join(path))),
                );
            }
        }

        Ok(Self {
            mailmap_blob: mailmap_blob(&repo, &config),
            config,
            files,
        })
    }
}

fn content(path: &Path) -> Content {
    let bytes = std::fs::read(path).map_err(|error| error.kind())?;

    Oid::hash_object(ObjectType::Blob, &bytes).map_err(|_| ErrorKind::Other)
}

/// The paths `name` is set to, with a leading `~` expanded as git expands it.
fn paths(dir: &Path, name: &str) -> Result<Vec<String>, TrunkError> {
    let output = UserGit::in_dir(dir)
        .args(["config", "--null", "--type=path", "--get-all", name])
        .output()
        .map_err(|e| TrunkError::new(Code::BlameError, e.to_string()))?;
    if !output.status.success() {
        return Err(TrunkError::new(Code::BlameError, refusal(&output)));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .split_terminator('\0')
        .map(str::to_owned)
        .collect())
}

/// The mailmap git reads from the repository's objects, which is HEAD's in a bare
/// repository that names none.
fn mailmap_blob(repo: &Repository, config: &UserConfig) -> Option<Oid> {
    let named = config.get("mailmap.blob").flatten();
    let revision = named.or_else(|| repo.is_bare().then_some("HEAD:.mailmap"))?;

    repo.revparse_single(revision).ok().map(|blob| blob.id())
}
