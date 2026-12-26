use std::io::ErrorKind;
use std::path::Path;

use git2::{ObjectType, Oid, Repository};
use trunk_git::error::{Code, TrunkError};
use trunk_git::reported_size::read_reported_size;
use trunk_git::user_config::UserConfig;

use super::ROOT_LIST;
use crate::user_git::{self, UserGit, refusal};

/// Everything outside the commits themselves that decides whom git credits: the
/// configuration, the ignore lists, the mailmaps and where the history is cut short.
/// Two equal values of one repository blame a file at a commit alike.
#[derive(PartialEq, Eq)]
pub(super) struct BlameSettings {
    config: UserConfig,
    files: Vec<Content>,
    mailmap_blob: Option<Oid>,
}

type Content = Result<Oid, ErrorKind>;

/// The configuration a blame of committed text reads.
const READ_BY_BLAME: &str = r"^(blame|core|diff|mailmap)\.";

const NAMING_FILES: [&str; 2] = ["blame.ignorerevsfile", "mailmap.file"];

impl BlameSettings {
    pub(super) fn read(dir: &Path) -> Result<Self, TrunkError> {
        let repo = Repository::open(dir)?;
        let config = UserConfig::read(&repo, READ_BY_BLAME, Code::BlameError, user_git::command)?;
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
                    paths(&repo, name)?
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
    let bytes = read_reported_size(path).map_err(|error| error.kind())?;

    Oid::hash_object(ObjectType::Blob, &bytes).map_err(|_| ErrorKind::Other)
}

fn paths(repo: &Repository, name: &str) -> Result<Vec<String>, TrunkError> {
    let output = UserGit::in_repository(repo)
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
    let named = config.get("mailmap.blob");
    let revision = named.or_else(|| repo.is_bare().then_some("HEAD:.mailmap"))?;

    repo.revparse_single(revision).ok().map(|blob| blob.id())
}
