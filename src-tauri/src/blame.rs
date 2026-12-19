//! Blame read from the user's git, so it honors their ignore list, mailmap and marking
//! settings as their terminal does
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::collections::{BTreeMap, HashMap};
use std::io::{Seek, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;

use crate::user_git::{UserGit, refusal};

/// Lines of one version of a file, numbered from 1, both ends included.
pub struct BlameQuery<'a> {
    pub rev: BlameRev,
    pub path: &'a [u8],
    pub lines: RangeInclusive<u32>,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

/// The changes blame looks past to the commit that wrote a line's text, each off as
/// in a plain `git blame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// Changes that only changed whitespace (`-w`).
    pub ignore_whitespace: bool,
    /// Lines moved or copied within the file (`-M`).
    pub moves: bool,
    /// Lines moved or copied from other files the same commit changed (`-C`).
    pub copies: bool,
}

/// The lists of commits blame passes over, crediting each line they changed to the
/// commit before them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoreLists {
    /// The lists the user's git configuration names in `blame.ignoreRevsFile`.
    pub configured: bool,
    /// The repository's root `.git-blame-ignore-revs`, which git itself reads only where
    /// its configuration names it.
    pub root: bool,
}

/// The lists the repository at `dir` has: whether the user's git configures any, and
/// whether it holds a root list no configuration names.
///
/// # Errors
///
/// Returns `blame_error` when git cannot read the configuration, and the git error
/// when the repository will not open.
pub fn ignore_lists_in(dir: &Path) -> Result<IgnoreLists, TrunkError> {
    Ok(IgnoreLists {
        configured: !configured_lists(dir)?.is_empty(),
        root: root_list(dir)?.is_some(),
    })
}

/// The lists `blame.ignoreRevsFile` names for the repository at `dir`, as written
/// but for a leading `~`.
fn configured_lists(dir: &Path) -> Result<Vec<PathBuf>, TrunkError> {
    let output = UserGit::in_dir(dir)
        .args(["config", "--null", "--type=path", "--get-all"])
        .arg("blame.ignoreRevsFile")
        .output()
        .map_err(|e| TrunkError::new("blame_error", e.to_string()))?;
    match output.status.code() {
        Some(0) => {}
        Some(1) => return Ok(Vec::new()),
        _ => return Err(TrunkError::new("blame_error", refusal(&output))),
    }

    let lists = String::from_utf8_lossy(&output.stdout)
        .split_terminator('\0')
        .filter(|list| !list.is_empty())
        .map(PathBuf::from)
        .collect();

    Ok(lists)
}

/// The repository's root list, when it has one no configuration names. Git reads a
/// relative configured list from the root of the working tree.
fn root_list(dir: &Path) -> Result<Option<PathBuf>, TrunkError> {
    let repo = git2::Repository::open(dir)?;
    let Some(root) = repo.workdir() else {
        return Ok(None);
    };
    let list = root.join(ROOT_LIST);
    if !list.is_file() {
        return Ok(None);
    }

    let named = configured_lists(dir)?
        .iter()
        .any(|configured| same_file(&root.join(configured), &list));

    Ok((!named).then_some(list))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The version of the file blame reads.
pub enum BlameRev {
    Commit(git2::Oid),
    /// The commit the current branch points at.
    Head,
    /// The file as staged, whose lines no commit holds yet read as not committed.
    Index,
}

impl TryFrom<RevSpec> for BlameRev {
    type Error = TrunkError;

    /// Reads the side of a diff a line is shown on. The working tree has no side
    /// of its own to blame, since its lines are the index's or not committed yet.
    fn try_from(rev: RevSpec) -> Result<Self, TrunkError> {
        match rev {
            RevSpec::Commit { oid } => git2::Oid::from_str(&oid)
                .map(Self::Commit)
                .map_err(|e| TrunkError::new("invalid_oid", e.to_string())),
            RevSpec::Head => Ok(Self::Head),
            RevSpec::Index => Ok(Self::Index),
            RevSpec::WorkingTree | RevSpec::Empty => Err(TrunkError::new(
                "blame_rev",
                format!(
                    "Blame reads a commit, HEAD or the index, not {}.",
                    rev.to_url_token()
                ),
            )),
        }
    }
}

/// Blames `query` in the repository at `dir` with the user's git, so their mailmap
/// and the ignore lists `query` asks for apply.
///
/// # Errors
///
/// Returns `blame_ignore_list` with git's reason when git refuses an ignore list and
/// blames without them, `blame_error` with git's reason when git will not start or
/// refuses otherwise, or when the file is not staged where the index is blamed,
/// `blame_timeout` when git runs past its deadline, and `blame_output` when its
/// output breaks the porcelain format.
pub async fn blame(dir: &Path, query: &BlameQuery<'_>) -> Result<Blame, TrunkError> {
    let path = trunk_git::staging::git_path(query.path)?;
    if matches!(query.rev, BlameRev::Index) && head_unborn(dir)? {
        return Ok(not_committed(query));
    }

    let output = run(dir, query, path, query.ignore_lists).await?;
    if output.status.success() {
        return parse_porcelain(&output.stdout);
    }

    let reason = refusal(&output);
    let without = IgnoreLists {
        configured: false,
        root: false,
    };
    let lists_refused = query.ignore_lists != without
        && run(dir, query, path, without)
            .await
            .is_ok_and(|output| output.status.success());
    if lists_refused {
        return Err(TrunkError::new("blame_ignore_list", reason));
    }

    Err(TrunkError::new("blame_error", reason))
}

/// Runs git blame for `query`, passing over the commits `ignore_lists` name.
async fn run(
    dir: &Path,
    query: &BlameQuery<'_>,
    path: &Path,
    ignore_lists: IgnoreLists,
) -> Result<std::process::Output, TrunkError> {
    let mut git = UserGit::in_dir(dir);
    // Without the markers a run cannot say an ignored commit moved its credit, and
    // without `--root` the first commit reads as the edge of history.
    git.args(["-c", "blame.markIgnoredLines=true"])
        .args(["-c", "blame.markUnblamableLines=true"])
        .args(["blame", "--porcelain", "--root"])
        .arg(format!("-L{},{}", query.lines.start(), query.lines.end()));
    if query.detection.ignore_whitespace {
        git.arg("-w");
    }
    if query.detection.moves {
        git.arg("-M");
    }
    if query.detection.copies {
        git.arg("-C");
    }
    if !ignore_lists.configured {
        git.arg("--no-ignore-revs-file");
    }
    if ignore_lists.root
        && let Some(root) = root_list(dir)?
    {
        git.arg("--ignore-revs-file").arg(root);
    }
    match query.rev {
        BlameRev::Commit(commit) => {
            git.arg(commit.to_string());
        }
        BlameRev::Head => {
            git.arg("HEAD");
        }
        BlameRev::Index => {
            git.args(["--contents", "-", "HEAD"])
                .stdin(staged_text(dir, path)?.into());
        }
    }
    git.arg("--").arg(path);

    git.spawn()
        .map_err(|e| TrunkError::new("blame_error", e.to_string()))?
        .wait_bounded(DEADLINE)
        .await
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => TrunkError::new(
                "blame_timeout",
                format!(
                    "git blame ran past {} seconds and was stopped.",
                    DEADLINE.as_secs()
                ),
            ),
            _ => TrunkError::new("blame_error", e.to_string()),
        })
}

const DEADLINE: Duration = Duration::from_secs(10);

/// The list GitHub reads from the root of a repository.
const ROOT_LIST: &str = ".git-blame-ignore-revs";

/// Whether the repository at `dir` has no commit yet, when no commit holds any line.
fn head_unborn(dir: &Path) -> Result<bool, TrunkError> {
    match git2::Repository::open(dir)?.head() {
        Ok(_) => Ok(false),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(true),
        Err(error) => Err(error.into()),
    }
}

/// The file at `path` as the index of the repository at `dir` stages it, ready for
/// git to read.
fn staged_text(dir: &Path, path: &Path) -> Result<std::fs::File, TrunkError> {
    let repo = git2::Repository::open(dir)?;
    let entry = repo.index()?.get_path(path, 0).ok_or_else(|| {
        TrunkError::new("blame_error", format!("{} is not staged.", path.display()))
    })?;
    let blob = repo.find_blob(entry.id)?;

    let mut text =
        tempfile::tempfile().map_err(|e| TrunkError::new("blame_error", e.to_string()))?;
    text.write_all(blob.content())
        .and_then(|()| text.rewind())
        .map_err(|e| TrunkError::new("blame_error", e.to_string()))?;

    Ok(text)
}

/// The lines `query` asks for, none of which a commit holds.
fn not_committed(query: &BlameQuery<'_>) -> Blame {
    let (source_path, source_path_bytes) = trunk_git::repository::display_git_path(query.path);

    Blame {
        runs: vec![BlameRun {
            line: *query.lines.start(),
            count: query.lines.end() - query.lines.start() + 1,
            commit: None,
            source_path,
            source_path_bytes,
            source_line: *query.lines.start(),
            credit: Credit::Changed,
            before: None,
        }],
        commits: BTreeMap::new(),
    }
}

/// The commit that last changed each line of a range, and what Trunk shows of it.
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub struct Blame {
    pub runs: Vec<BlameRun>,
    /// Each commit a run credits, by its full oid.
    pub commits: BTreeMap<String, BlameCommit>,
}

/// Consecutive lines one commit last changed, which also stood together in that commit.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BlameRun {
    /// The run's first line in the blamed file, numbered from 1.
    pub line: u32,
    pub count: u32,
    /// The commit that last changed the lines, or none where they are not committed yet.
    pub commit: Option<String>,
    /// Where the lines stood in that commit, which differs from the blamed file's
    /// path and line when the file was renamed or the lines moved since.
    pub source_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path_bytes: Option<Vec<u8>>,
    pub source_line: u32,
    pub credit: Credit,
    /// The file as it stood in the parent the run's commit changed it from, or none
    /// where that commit added the file or has no parent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<FileAtCommit>,
}

/// A file as one commit holds it.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct FileAtCommit {
    pub commit: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_bytes: Option<Vec<u8>>,
}

/// Why the run's commit holds the credit.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Credit {
    /// The commit changed these lines.
    Changed,
    /// A commit the ignore list names changed them later, and the credit passed back
    /// over it to this one.
    PassedOverIgnored,
    /// The ignore list names this commit, but no earlier commit holds these lines.
    Unblamable,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BlameCommit {
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    /// History stops at this commit, as at a shallow clone's edge, so the lines may be
    /// older than it.
    pub boundary: bool,
}

/// Reads `git blame --porcelain` output.
///
/// Each run opens with a header naming its line count, then the commit's details the
/// first time that commit appears, then the run's metadata. Every line, the run's
/// first included, ends with its text after a tab.
///
/// # Errors
///
/// Returns `blame_output` when the output breaks that format.
pub fn parse_porcelain(output: &[u8]) -> Result<Blame, TrunkError> {
    let mut blame = Blame::default();
    // Git names a commit's file once, unless the commit's lines come from several.
    let mut files: HashMap<String, File> = HashMap::new();
    let mut lines = output.split(|byte| *byte == b'\n');

    while let Some(header) = lines.next() {
        if header.is_empty() {
            continue;
        }
        let header = Header::parse(header)?;

        let mut fields = Fields::default();
        loop {
            let line = lines
                .next()
                .ok_or_else(|| malformed("a line ends before its text"))?;
            if line.first() == Some(&b'\t') {
                break;
            }
            fields.read(line)?;
        }

        let Some(count) = header.count else {
            continue;
        };
        if let Some(commit) = fields.commit()?
            && header.committed()
        {
            blame.commits.insert(header.oid.clone(), commit);
        }
        if let Some(path) = fields.filename.take() {
            let before = fields.previous.take();
            files.insert(header.oid.clone(), File { path, before });
        }
        let file = files
            .get(&header.oid)
            .ok_or_else(|| malformed(&format!("the run at line {} names no file", header.line)))?;
        blame.runs.push(fields.run(header, count, file));
    }

    if let Some(run) = blame
        .runs
        .iter()
        .filter_map(|run| run.commit.as_ref())
        .find(|commit| !blame.commits.contains_key(*commit))
    {
        return Err(malformed(&format!("no details for commit {run}")));
    }

    Ok(blame)
}

struct Header {
    oid: String,
    source_line: u32,
    line: u32,
    /// Present on a run's first line only.
    count: Option<u32>,
}

impl Header {
    fn parse(line: &[u8]) -> Result<Self, TrunkError> {
        let text = std::str::from_utf8(line).map_err(|_| malformed("a header is not text"))?;
        let mut parts = text.split(' ');
        let oid = parts
            .next()
            .filter(|oid| {
                matches!(oid.len(), 40 | 64) && oid.bytes().all(|b| b.is_ascii_hexdigit())
            })
            .ok_or_else(|| malformed(&format!("a header names no commit: {text}")))?;
        let source_line = number(parts.next(), text)?;
        let line = number(parts.next(), text)?;
        let count = parts
            .next()
            .map(|count| number(Some(count), text))
            .transpose()?;

        Ok(Self {
            oid: oid.to_owned(),
            source_line,
            line,
            count,
        })
    }

    /// Git names lines it took from the contents it was given, which no commit
    /// holds yet, with an oid of zeros.
    fn committed(&self) -> bool {
        self.oid.bytes().any(|digit| digit != b'0')
    }
}

/// The file a commit's lines came from, and where they stood before that commit,
/// which git prints together.
struct File {
    path: Vec<u8>,
    before: Option<(String, Vec<u8>)>,
}

fn number(part: Option<&str>, header: &str) -> Result<u32, TrunkError> {
    part.and_then(|part| part.parse().ok())
        .ok_or_else(|| malformed(&format!("a header holds no line number: {header}")))
}

/// The metadata between a header and its line's text.
#[derive(Default)]
struct Fields {
    summary: Option<String>,
    author_name: Option<String>,
    author_email: Option<String>,
    author_timestamp: Option<i64>,
    committer_name: Option<String>,
    committer_email: Option<String>,
    committer_timestamp: Option<i64>,
    boundary: bool,
    filename: Option<Vec<u8>>,
    previous: Option<(String, Vec<u8>)>,
    credit: Option<Credit>,
}

impl Fields {
    /// Keeps the fields Trunk shows and passes over the rest, which a newer git may add.
    fn read(&mut self, line: &[u8]) -> Result<(), TrunkError> {
        let mut parts = line.splitn(2, |byte| *byte == b' ');
        let key = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default();
        let text = || String::from_utf8_lossy(value).into_owned();

        match key {
            b"summary" => self.summary = Some(text()),
            b"author" => self.author_name = Some(text()),
            b"author-mail" => self.author_email = Some(email(&text())),
            b"author-time" => self.author_timestamp = Some(timestamp(&text())?),
            b"committer" => self.committer_name = Some(text()),
            b"committer-mail" => self.committer_email = Some(email(&text())),
            b"committer-time" => self.committer_timestamp = Some(timestamp(&text())?),
            b"boundary" => self.boundary = true,
            b"filename" => self.filename = Some(unquote(value)?),
            b"previous" => self.previous = Some(previous(value)?),
            b"ignored" => self.credit = Some(Credit::PassedOverIgnored),
            b"unblamable" => self.credit = Some(Credit::Unblamable),
            _ => {}
        }

        Ok(())
    }

    /// The commit's details, which git prints the first time a commit appears.
    fn commit(&mut self) -> Result<Option<BlameCommit>, TrunkError> {
        let Some(author_name) = self.author_name.take() else {
            return Ok(None);
        };
        let missing = |field: &str| malformed(&format!("a commit's details lack its {field}"));

        Ok(Some(BlameCommit {
            summary: self.summary.take().ok_or_else(|| missing("summary"))?,
            author_name,
            author_email: self
                .author_email
                .take()
                .ok_or_else(|| missing("author-mail"))?,
            author_timestamp: self
                .author_timestamp
                .ok_or_else(|| missing("author-time"))?,
            committer_name: self
                .committer_name
                .take()
                .ok_or_else(|| missing("committer"))?,
            committer_email: self
                .committer_email
                .take()
                .ok_or_else(|| missing("committer-mail"))?,
            committer_timestamp: self
                .committer_timestamp
                .ok_or_else(|| missing("committer-time"))?,
            boundary: self.boundary,
        }))
    }

    fn run(self, header: Header, count: u32, file: &File) -> BlameRun {
        let (source_path, source_path_bytes) = trunk_git::repository::display_git_path(&file.path);
        let before = file.before.as_ref().map(|(commit, path)| {
            let (path, path_bytes) = trunk_git::repository::display_git_path(path);
            FileAtCommit {
                commit: commit.clone(),
                path,
                path_bytes,
            }
        });

        BlameRun {
            line: header.line,
            count,
            commit: header.committed().then_some(header.oid),
            source_path,
            source_path_bytes,
            source_line: header.source_line,
            credit: self.credit.unwrap_or(Credit::Changed),
            before,
        }
    }
}

/// The commit and path a `previous` line names, split at the space after the oid.
fn previous(field: &[u8]) -> Result<(String, Vec<u8>), TrunkError> {
    let mut parts = field.splitn(2, |byte| *byte == b' ');
    let commit = parts.next().unwrap_or_default();
    let path = parts
        .next()
        .ok_or_else(|| malformed("a previous line names no path"))?;

    Ok((String::from_utf8_lossy(commit).into_owned(), unquote(path)?))
}

fn email(field: &str) -> String {
    field
        .strip_prefix('<')
        .and_then(|inner| inner.strip_suffix('>'))
        .unwrap_or(field)
        .to_owned()
}

fn timestamp(field: &str) -> Result<i64, TrunkError> {
    field
        .parse()
        .map_err(|_| malformed(&format!("a time is not a number: {field}")))
}

/// A path as the porcelain prints it: in double quotes with C escapes when it holds a
/// byte that needs one, else as it is.
fn unquote(field: &[u8]) -> Result<Vec<u8>, TrunkError> {
    let Some(quoted) = field.strip_prefix(b"\"") else {
        return Ok(field.to_vec());
    };
    let quoted = quoted
        .strip_suffix(b"\"")
        .ok_or_else(|| malformed("a quoted path has no closing quote"))?;

    let mut path = Vec::with_capacity(quoted.len());
    let mut bytes = quoted.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            path.push(byte);
            continue;
        }
        let escape = bytes
            .next()
            .ok_or_else(|| malformed("a quoted path ends in a backslash"))?;
        let decoded = match escape {
            b'a' => 0x07,
            b'b' => 0x08,
            b't' => b'\t',
            b'n' => b'\n',
            b'v' => 0x0b,
            b'f' => 0x0c,
            b'r' => b'\r',
            b'"' | b'\\' => escape,
            b'0'..=b'3' => {
                let mut value = escape - b'0';
                for _ in 0..2 {
                    let digit = bytes
                        .next()
                        .filter(u8::is_ascii_digit)
                        .filter(|digit| *digit < b'8')
                        .ok_or_else(|| malformed("a quoted path holds a broken octal escape"))?;
                    value = value * 8 + (digit - b'0');
                }
                value
            }
            _ => return Err(malformed("a quoted path holds an unknown escape")),
        };
        path.push(decoded);
    }

    Ok(path)
}

fn malformed(what: &str) -> TrunkError {
    TrunkError::new(
        "blame_output",
        format!("git blame printed output Trunk cannot read: {what}."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEO: &str = "1111111111111111111111111111111111111111";
    const MIA: &str = "2222222222222222222222222222222222222222";

    fn details(oid: &str, header: &str, name: &str, summary: &str) -> String {
        format!(
            "{oid} {header}\n\
             author {name}\n\
             author-mail <{name}@example.invalid>\n\
             author-time 1700000000\n\
             author-tz +0100\n\
             committer Ci\n\
             committer-mail <ci@example.invalid>\n\
             committer-time 1700000100\n\
             committer-tz +0000\n\
             summary {summary}\n"
        )
    }

    fn commit(name: &str, summary: &str) -> BlameCommit {
        BlameCommit {
            summary: summary.to_owned(),
            author_name: name.to_owned(),
            author_email: format!("{name}@example.invalid"),
            author_timestamp: 1_700_000_000,
            committer_name: "Ci".to_owned(),
            committer_email: "ci@example.invalid".to_owned(),
            committer_timestamp: 1_700_000_100,
            boundary: false,
        }
    }

    fn run(line: u32, count: u32, oid: &str, source_line: u32) -> BlameRun {
        BlameRun {
            line,
            count,
            commit: Some(oid.to_owned()),
            source_path: "retry.ts".to_owned(),
            source_path_bytes: None,
            source_line,
            credit: Credit::Changed,
            before: None,
        }
    }

    #[test]
    fn a_run_credits_its_commit_with_the_author_and_summary_git_printed() {
        let output = format!(
            "{}filename retry.ts\n\tbaseMs: 200,\n{LEO} 12 11\n\tmaxMs: 2500,\n",
            details(LEO, "11 10 2", "Leo", "Give busy servers more time"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(
            blame,
            Blame {
                runs: vec![run(10, 2, LEO, 11)],
                commits: BTreeMap::from([(
                    LEO.to_owned(),
                    commit("Leo", "Give busy servers more time")
                )]),
            }
        );
    }

    #[test]
    fn a_commit_seen_before_is_credited_without_its_details_or_path_again() {
        let output = format!(
            "{}filename retry.ts\n\tone\n{}filename retry.ts\n\ttwo\n\
             {LEO} 7 3 1\n\tthree\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
            details(MIA, "2 2 1", "Mia", "Wait"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(
            blame,
            Blame {
                runs: vec![run(1, 1, LEO, 1), run(2, 1, MIA, 2), run(3, 1, LEO, 7)],
                commits: BTreeMap::from([
                    (LEO.to_owned(), commit("Leo", "Retry")),
                    (MIA.to_owned(), commit("Mia", "Wait")),
                ]),
            }
        );
    }

    #[test]
    fn a_run_names_the_file_as_it_stood_before_its_commit_changed_it() {
        let output = format!(
            "{}previous {MIA} src/retry.ts\nfilename retry.ts\n\tline\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(
            blame.runs[0].before,
            Some(FileAtCommit {
                commit: MIA.to_owned(),
                path: "src/retry.ts".to_owned(),
                path_bytes: None,
            })
        );
    }

    #[test]
    fn a_commit_seen_again_still_names_the_file_before_it() {
        let output = format!(
            "{}previous {MIA} retry.ts\nfilename retry.ts\n\tone\n{LEO} 3 3 1\n\tthree\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(blame.runs[1].before, blame.runs[0].before);
    }

    #[test]
    fn the_file_before_reads_back_as_the_name_git_holds() {
        let output = format!(
            "{}previous {MIA} \"caf\\303\\251 \\\"x\\\".ts\"\nfilename retry.ts\n\tline\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        let before = blame.runs[0].before.as_ref().unwrap();
        assert_eq!(before.path, "café \"x\".ts");
    }

    #[test]
    fn a_quoted_path_reads_back_as_the_name_git_holds() {
        let output = format!(
            "{}filename \"src/we ird\\\"\\tcaf\\303\\251.ts\"\n\tline\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(blame.runs[0].source_path, "src/we ird\"\tcafé.ts");
        assert_eq!(blame.runs[0].source_path_bytes, None);
    }

    #[test]
    fn a_path_that_is_not_utf8_keeps_its_bytes() {
        let output = format!(
            "{}filename \"caf\\351.ts\"\n\tline\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(blame.runs[0].source_path, "caf\\xe9.ts");
        assert_eq!(
            blame.runs[0].source_path_bytes,
            Some(b"caf\xe9.ts".to_vec())
        );
    }

    #[test]
    fn a_run_says_when_its_credit_passed_over_an_ignored_commit() {
        let output = format!(
            "{}filename retry.ts\nignored\n\tone\n{}filename retry.ts\nunblamable\n\ttwo\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
            details(MIA, "2 2 1", "Mia", "Reformat"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        let credits: Vec<Credit> = blame.runs.iter().map(|run| run.credit).collect();
        assert_eq!(credits, [Credit::PassedOverIgnored, Credit::Unblamable]);
    }

    #[test]
    fn a_commit_at_the_edge_of_history_is_marked_as_a_boundary() {
        let output = format!(
            "{}boundary\nfilename retry.ts\n\tline\n",
            details(LEO, "1 1 1", "Leo", "Retry"),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert!(blame.commits[LEO].boundary);
    }

    #[test]
    fn a_run_whose_commit_never_got_its_details_is_refused() {
        let output = format!("{LEO} 1 1 1\nfilename retry.ts\n\tline\n");

        let error = parse_porcelain(output.as_bytes()).unwrap_err();

        assert_eq!(error.code, "blame_output");
    }

    #[test]
    fn a_diff_side_names_the_version_blame_reads() {
        let commit = RevSpec::Commit {
            oid: LEO.to_owned(),
        };

        let revs = [commit, RevSpec::Head, RevSpec::Index].map(BlameRev::try_from);

        assert!(matches!(
            revs,
            [Ok(BlameRev::Commit(oid)), Ok(BlameRev::Head), Ok(BlameRev::Index)]
                if oid.to_string() == LEO
        ));
    }

    #[test]
    fn a_side_no_commit_can_stand_for_is_refused() {
        let refusals = [RevSpec::WorkingTree, RevSpec::Empty].map(BlameRev::try_from);

        assert!(matches!(
            refusals,
            [Err(TrunkError { ref code, .. }), Err(TrunkError { code: ref other, .. })]
                if code == "blame_rev" && other == "blame_rev"
        ));
    }

    #[test]
    fn a_commit_that_is_no_object_id_is_refused() {
        let rev = RevSpec::Commit {
            oid: "main".to_owned(),
        };

        let error = BlameRev::try_from(rev).err().unwrap();

        assert_eq!(error.code, "invalid_oid");
    }

    #[test]
    fn lines_not_committed_yet_credit_no_commit() {
        const NOT_COMMITTED: &str = "0000000000000000000000000000000000000000";
        let output = format!(
            "{}previous {LEO} retry.ts
filename retry.ts
	maxMs: 2500,
",
            details(
                NOT_COMMITTED,
                "2 2 1",
                "External file (--contents)",
                "Version of retry.ts from standard input"
            ),
        );

        let blame = parse_porcelain(output.as_bytes()).unwrap();

        assert_eq!(
            blame,
            Blame {
                runs: vec![BlameRun {
                    commit: None,
                    before: Some(FileAtCommit {
                        commit: LEO.to_owned(),
                        path: "retry.ts".to_owned(),
                        path_bytes: None,
                    }),
                    ..run(2, 1, LEO, 2)
                }],
                commits: BTreeMap::new(),
            }
        );
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use git2::{Repository, Signature, Time};
    use trunk_git::test_repo::{commit_files_as, fixture, head_commit, stage, stage_move};

    fn by(name: &str, seconds: i64) -> Signature<'static> {
        Signature::new(
            name,
            &format!("{name}@example.invalid"),
            &Time::new(seconds, 0),
        )
        .unwrap()
    }

    const CONFIGURED: IgnoreLists = IgnoreLists {
        configured: true,
        root: false,
    };

    const PLAIN: Detection = Detection {
        ignore_whitespace: false,
        moves: false,
        copies: false,
    };

    /// Blames `path` at HEAD of the repository in `dir`, opened here so the future
    /// holds no borrowed repository across the wait.
    async fn blame_at_head(dir: &Path, path: &str, lines: RangeInclusive<u32>) -> Blame {
        let query = BlameQuery {
            rev: BlameRev::Commit(head_commit(&Repository::open(dir).unwrap())),
            path: path.as_bytes(),
            lines,
            ignore_lists: CONFIGURED,
            detection: PLAIN,
        };

        blame(dir, &query).await.unwrap()
    }

    /// Blames `path` as the index of the repository in `dir` holds it.
    async fn blame_staged(dir: &Path, path: &str, lines: RangeInclusive<u32>) -> Blame {
        let query = BlameQuery {
            rev: BlameRev::Index,
            path: path.as_bytes(),
            lines,
            ignore_lists: CONFIGURED,
            detection: PLAIN,
        };

        blame(dir, &query).await.unwrap()
    }

    /// Commits Mia's `retry.ts`, then Leo's commit that only strips the trailing
    /// spaces from its second line, and returns Leo's.
    fn reformatted(repo: &Repository) -> git2::Oid {
        commit_files_as(
            repo,
            &[("retry.ts", Some("a\nb  \nc\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            repo,
            &[("retry.ts", Some("a\nb\nc\n"))],
            &by("Leo", 200),
            "Format",
        );

        head_commit(repo)
    }

    /// Writes the list at `name` in the working tree of `dir`, naming `commit`.
    fn list(dir: &Path, name: &str, commit: git2::Oid) {
        std::fs::write(dir.join(name), format!("{commit}\n")).unwrap();
    }

    fn configure_list(repo: &Repository, name: &str) {
        repo.config()
            .unwrap()
            .set_str("blame.ignoreRevsFile", name)
            .unwrap();
    }

    /// Blames the second line of `retry.ts` at HEAD of the repository in `dir`,
    /// passing over the commits `ignore_lists` name.
    async fn blame_line_two(dir: &Path, ignore_lists: IgnoreLists) -> Result<Blame, TrunkError> {
        let query = BlameQuery {
            rev: BlameRev::Head,
            path: b"retry.ts",
            lines: 2..=2,
            ignore_lists,
            detection: PLAIN,
        };

        blame(dir, &query).await
    }

    fn authors(blame: &Blame) -> Vec<(u32, u32, &str)> {
        blame
            .runs
            .iter()
            .map(|run| {
                (
                    run.line,
                    run.count,
                    run.commit.as_ref().map_or("not committed yet", |commit| {
                        blame.commits[commit].author_name.as_str()
                    }),
                )
            })
            .collect()
    }

    /// Blames `path` at HEAD of the repository in `dir`, looking past the changes
    /// `detection` names.
    async fn blame_detecting(
        dir: &Path,
        path: &str,
        lines: RangeInclusive<u32>,
        detection: Detection,
    ) -> Blame {
        let query = BlameQuery {
            rev: BlameRev::Head,
            path: path.as_bytes(),
            lines,
            ignore_lists: CONFIGURED,
            detection,
        };

        blame(dir, &query).await.unwrap()
    }

    #[tokio::test]
    async fn a_reindented_line_is_credited_to_its_author_where_whitespace_is_ignored() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("if (done) {\nreturn;\n}\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("if (done) {\n    return;\n}\n"))],
            &by("Leo", 200),
            "Indent",
        );
        let detection = Detection {
            ignore_whitespace: true,
            ..PLAIN
        };

        let blame = blame_detecting(dir.path(), "retry.ts", 2..=2, detection).await;

        assert_eq!(authors(&blame), [(2, 1, "Mia")]);
    }

    #[tokio::test]
    async fn a_line_moved_within_its_file_is_credited_to_its_author_where_moves_are_detected() {
        let (dir, repo) = fixture();
        let moved = "const attempts = computeRetryAttempts(configuration);\n";
        commit_files_as(
            &repo,
            &[("retry.ts", Some(&format!("{moved}a\nb\nc\n")))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some(&format!("a\nb\nc\n{moved}")))],
            &by("Leo", 200),
            "Move",
        );
        let detection = Detection {
            moves: true,
            ..PLAIN
        };

        let blame = blame_detecting(dir.path(), "retry.ts", 4..=4, detection).await;

        assert_eq!(authors(&blame), [(4, 1, "Mia")]);
    }

    #[tokio::test]
    async fn a_line_moved_from_another_file_names_that_file_where_copies_are_detected() {
        let (dir, repo) = fixture();
        let helper = "export function backOff(attempt: number): number {\n  return Math.min(30_000, 2 ** attempt * 100);\n}\n";
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n")), ("backoff.ts", Some(helper))],
            &by("Mia", 100),
            "Back off",
        );
        commit_files_as(
            &repo,
            &[
                ("retry.ts", Some(&format!("a\n{helper}"))),
                ("backoff.ts", None),
            ],
            &by("Leo", 200),
            "Inline the back-off",
        );
        let detection = Detection {
            copies: true,
            ..PLAIN
        };

        let blame = blame_detecting(dir.path(), "retry.ts", 2..=4, detection).await;

        assert_eq!(authors(&blame), [(2, 3, "Mia")]);
        assert_eq!(blame.runs[0].source_path, "backoff.ts");
    }

    #[tokio::test]
    async fn each_line_is_credited_to_the_commit_that_last_changed_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\nc\nd\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nB\nC\nd\n"))],
            &by("Leo", 200),
            "Wait",
        );

        let blame = blame_at_head(dir.path(), "retry.ts", 1..=4).await;

        assert_eq!(
            authors(&blame),
            [(1, 1, "Mia"), (2, 2, "Leo"), (4, 1, "Mia")]
        );
        let leo = &blame.commits[blame.runs[1].commit.as_ref().unwrap()];
        assert_eq!((leo.summary.as_str(), leo.author_timestamp), ("Wait", 200));
    }

    #[tokio::test]
    async fn only_the_asked_lines_are_blamed() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\nc\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nB\nc\n"))],
            &by("Leo", 200),
            "Wait",
        );

        let blame = blame_at_head(dir.path(), "retry.ts", 2..=2).await;

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
        assert_eq!(blame.commits.len(), 1);
    }

    #[tokio::test]
    async fn a_line_older_than_a_rename_names_the_path_it_stood_at() {
        let (dir, repo) = fixture();
        let before = "one\ntwo\nthree\nfour\nfive\nsix\n";
        let after = "one\ntwo\nthree\nfour\nfive\nSIX\n";
        commit_files_as(
            &repo,
            &[("retry.ts", Some(before))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[("retry.ts", None), ("backoff.ts", Some(after))],
            &by("Leo", 200),
            "Rename",
        );

        let blame = blame_at_head(dir.path(), "backoff.ts", 1..=1).await;

        assert_eq!(authors(&blame), [(1, 1, "Mia")]);
        assert_eq!(blame.runs[0].source_path, "retry.ts");
    }

    #[tokio::test]
    async fn a_line_names_the_file_as_it_stood_before_the_commit_that_changed_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let first = head_commit(&repo);
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nB\n"))],
            &by("Leo", 200),
            "Wait",
        );

        let blame = blame_at_head(dir.path(), "retry.ts", 2..=2).await;

        assert_eq!(
            blame.runs[0].before,
            Some(FileAtCommit {
                commit: first.to_string(),
                path: "retry.ts".to_owned(),
                path_bytes: None,
            })
        );
    }

    #[tokio::test]
    async fn a_line_changed_in_a_rename_names_the_old_path_before_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("one\ntwo\nthree\nfour\nfive\nsix\n"))],
            &by("Mia", 100),
            "Retry",
        );
        commit_files_as(
            &repo,
            &[
                ("retry.ts", None),
                ("backoff.ts", Some("one\ntwo\nthree\nfour\nfive\nSIX\n")),
            ],
            &by("Leo", 200),
            "Rename",
        );

        let blame = blame_at_head(dir.path(), "backoff.ts", 6..=6).await;

        assert_eq!(blame.runs[0].before.as_ref().unwrap().path, "retry.ts");
    }

    #[tokio::test]
    async fn a_line_the_first_commit_wrote_names_nothing_before_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );

        let blame = blame_at_head(dir.path(), "retry.ts", 1..=1).await;

        assert_eq!(blame.runs[0].before, None);
    }

    #[tokio::test]
    async fn a_commit_the_repository_ignores_passes_its_credit_back() {
        let (dir, repo) = fixture();
        list(dir.path(), "ignored-revs", reformatted(&repo));
        configure_list(&repo, "ignored-revs");

        let blame = blame_line_two(dir.path(), CONFIGURED).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Mia")]);
        assert_eq!(blame.runs[0].credit, Credit::PassedOverIgnored);
    }

    #[tokio::test]
    async fn the_root_list_is_left_out_unless_asked_for() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));

        let blame = blame_line_two(dir.path(), CONFIGURED).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    }

    #[tokio::test]
    async fn the_root_list_passes_credit_back_when_asked_for() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));
        let lists = IgnoreLists {
            configured: true,
            root: true,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Mia")]);
        assert_eq!(blame.runs[0].credit, Credit::PassedOverIgnored);
    }

    #[tokio::test]
    async fn a_root_list_the_repository_lacks_is_passed_by() {
        let (dir, repo) = fixture();
        reformatted(&repo);
        let lists = IgnoreLists {
            configured: true,
            root: true,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    }

    #[tokio::test]
    async fn leaving_the_configured_lists_out_credits_the_commit_they_name() {
        let (dir, repo) = fixture();
        list(dir.path(), "ignored-revs", reformatted(&repo));
        configure_list(&repo, "ignored-revs");
        let lists = IgnoreLists {
            configured: false,
            root: false,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    }

    #[tokio::test]
    async fn a_configured_list_that_is_missing_is_refused_in_gits_words() {
        let (dir, repo) = fixture();
        reformatted(&repo);
        configure_list(&repo, "missing-revs");

        let error = blame_line_two(dir.path(), CONFIGURED).await.unwrap_err();

        assert_eq!(error.code, "blame_ignore_list");
        assert!(error.message.contains("missing-revs"), "{}", error.message);
    }

    #[tokio::test]
    async fn leaving_the_configured_lists_out_reads_past_a_missing_one() {
        let (dir, repo) = fixture();
        reformatted(&repo);
        configure_list(&repo, "missing-revs");
        let lists = IgnoreLists {
            configured: false,
            root: false,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    }

    #[tokio::test]
    async fn the_root_list_applies_with_the_configured_lists_left_out() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));
        configure_list(&repo, "missing-revs");
        let lists = IgnoreLists {
            configured: false,
            root: true,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Mia")]);
    }

    #[tokio::test]
    async fn a_root_list_the_configuration_names_leaves_with_the_configured_lists() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));
        configure_list(&repo, ROOT_LIST);
        let lists = IgnoreLists {
            configured: false,
            root: true,
        };

        let blame = blame_line_two(dir.path(), lists).await.unwrap();

        assert_eq!(authors(&blame), [(2, 1, "Leo")]);
    }

    #[test]
    fn a_repository_with_no_lists_offers_none() {
        let (dir, _repo) = fixture();

        let lists = ignore_lists_in(dir.path()).unwrap();

        assert_eq!(
            lists,
            IgnoreLists {
                configured: false,
                root: false
            }
        );
    }

    #[test]
    fn a_configured_list_is_offered_even_when_missing() {
        let (dir, repo) = fixture();
        configure_list(&repo, "missing-revs");

        let lists = ignore_lists_in(dir.path()).unwrap();

        assert_eq!(
            lists,
            IgnoreLists {
                configured: true,
                root: false
            }
        );
    }

    #[test]
    fn an_empty_configured_value_names_no_list() {
        let (dir, repo) = fixture();
        configure_list(&repo, "");

        let lists = ignore_lists_in(dir.path()).unwrap();

        assert!(!lists.configured);
    }

    #[test]
    fn a_root_list_no_configuration_names_is_offered() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));

        let lists = ignore_lists_in(dir.path()).unwrap();

        assert_eq!(
            lists,
            IgnoreLists {
                configured: false,
                root: true
            }
        );
    }

    #[test]
    fn a_root_list_the_configuration_names_is_offered_as_configured() {
        let (dir, repo) = fixture();
        list(dir.path(), ROOT_LIST, reformatted(&repo));
        configure_list(&repo, ROOT_LIST);

        let lists = ignore_lists_in(dir.path()).unwrap();

        assert_eq!(
            lists,
            IgnoreLists {
                configured: true,
                root: false
            }
        );
    }

    #[tokio::test]
    async fn the_first_commit_is_not_taken_for_the_edge_of_history() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );

        let blame = blame_at_head(dir.path(), "retry.ts", 1..=1).await;

        assert!(!blame.commits[blame.runs[0].commit.as_ref().unwrap()].boundary);
    }

    #[tokio::test]
    async fn a_path_the_commit_lacks_is_refused_in_gits_words() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let query = BlameQuery {
            rev: BlameRev::Commit(head_commit(&repo)),
            path: b"gone.ts",
            lines: 1..=1,
            ignore_lists: CONFIGURED,
            detection: PLAIN,
        };

        let error = blame(dir.path(), &query).await.unwrap_err();

        assert_eq!(error.code, "blame_error");
        assert!(error.message.contains("gone.ts"), "{}", error.message);
    }

    #[tokio::test]
    async fn head_is_the_commit_the_branch_points_at() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\n"))],
            &by("Mia", 100),
            "Retry",
        );
        let query = BlameQuery {
            rev: BlameRev::Head,
            path: b"retry.ts",
            lines: 1..=1,
            ignore_lists: CONFIGURED,
            detection: PLAIN,
        };

        let blame = blame(dir.path(), &query).await.unwrap();

        assert_eq!(authors(&blame), [(1, 1, "Mia")]);
    }

    #[tokio::test]
    async fn a_staged_line_is_not_committed_yet() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\nc\n"))],
            &by("Mia", 100),
            "Retry",
        );
        stage(&repo, &[("retry.ts", "a\nB\nc\nd\n")]);

        let blame = blame_staged(dir.path(), "retry.ts", 1..=4).await;

        assert_eq!(
            authors(&blame),
            [
                (1, 1, "Mia"),
                (2, 1, "not committed yet"),
                (3, 1, "Mia"),
                (4, 1, "not committed yet")
            ]
        );
    }

    #[tokio::test]
    async fn a_staged_line_names_the_committed_file_before_it() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Mia", 100),
            "Retry",
        );
        stage(&repo, &[("retry.ts", "a\nB\n")]);

        let blame = blame_staged(dir.path(), "retry.ts", 2..=2).await;

        assert_eq!(
            blame.runs[0].before,
            Some(FileAtCommit {
                commit: head_commit(&repo).to_string(),
                path: "retry.ts".to_owned(),
                path_bytes: None,
            })
        );
    }

    #[tokio::test]
    async fn the_index_is_blamed_without_the_working_tree_edits() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Mia", 100),
            "Retry",
        );
        std::fs::write(dir.path().join("retry.ts"), "a\nX\n").unwrap();

        let blame = blame_staged(dir.path(), "retry.ts", 2..=2).await;

        assert_eq!(authors(&blame), [(2, 1, "Mia")]);
    }

    #[tokio::test]
    async fn a_staged_rename_keeps_the_credit_of_the_lines_it_moved() {
        let (dir, repo) = fixture();
        commit_files_as(
            &repo,
            &[("retry.ts", Some("a\nb\n"))],
            &by("Mia", 100),
            "Retry",
        );
        stage_move(&repo, "retry.ts", "backoff.ts");

        let blame = blame_staged(dir.path(), "backoff.ts", 1..=2).await;

        assert_eq!(authors(&blame), [(1, 2, "Mia")]);
        assert_eq!(blame.runs[0].source_path, "retry.ts");
    }

    #[tokio::test]
    async fn every_staged_line_is_not_committed_yet_before_the_first_commit() {
        let (dir, repo) = fixture();
        stage(&repo, &[("retry.ts", "a\nb\n")]);

        let blame = blame_staged(dir.path(), "retry.ts", 1..=2).await;

        assert_eq!(authors(&blame), [(1, 2, "not committed yet")]);
    }
}
