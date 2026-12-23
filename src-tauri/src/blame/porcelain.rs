use std::collections::HashMap;

use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::display_git_path;

use super::runs::{Blame, BlameCommit, BlameRun, Credit, FileAtCommit};
use trunk_git::quoted_path::unquote;

/// Reads `git blame --porcelain` output.
///
/// Each run opens with a header naming its line count, then the commit's details the
/// first time that commit appears, then the run's metadata. Every line, the run's
/// first included, ends with its text after a tab.
///
/// # Errors
///
/// Returns `blame_output` when the output breaks that format.
pub(super) fn parse(output: &[u8]) -> Result<Blame, TrunkError> {
    let mut blame = Blame::default();
    // Git names a commit's file once, unless the commit's lines come from several.
    let mut files: HashMap<CommitId, File> = HashMap::new();
    let mut lines = output.split(|byte| *byte == b'\n');

    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }

        let header = Header::parse(line)?;
        let fields = Fields::read(&mut lines)?;
        let Some(count) = header.count else {
            continue;
        };

        if let Some(commit) = fields.commit()? {
            blame.commits.insert(header.commit, commit);
        }
        if !blame.commits.contains_key(&header.commit) {
            return Err(malformed(&format!("no details for {}", header.commit)));
        }
        if let Some(file) = fields.file()? {
            files.insert(header.commit, file);
        }
        let file = files
            .get(&header.commit)
            .ok_or_else(|| malformed(&format!("the run at line {} names no file", header.line)))?;

        blame.runs.push(BlameRun {
            line: header.line,
            count,
            commit: header.commit,
            source_path: file.path.clone(),
            source_path_bytes: file.path_bytes.clone(),
            source_line: header.source_line,
            credit: fields.credit(),
            before: file.before.clone(),
        });
    }

    Ok(blame)
}

struct Header {
    commit: CommitId,
    source_line: u32,
    line: u32,
    /// Present on a run's first line only.
    count: Option<u32>,
}

impl Header {
    fn parse(line: &[u8]) -> Result<Self, TrunkError> {
        let text = std::str::from_utf8(line).map_err(|_| malformed("a header is not text"))?;
        let mut parts = text.split(' ');
        let commit = parts
            .next()
            .and_then(|id| id.parse().ok())
            .ok_or_else(|| malformed(&format!("a header names no commit: {text}")))?;
        let number = |part: Option<&str>| {
            part.and_then(|part| part.parse().ok())
                .ok_or_else(|| malformed(&format!("a header holds no line number: {text}")))
        };
        let source_line = number(parts.next())?;
        let line = number(parts.next())?;
        let count = parts.next().map(|count| number(Some(count))).transpose()?;

        Ok(Self {
            commit,
            source_line,
            line,
            count,
        })
    }
}

/// The file a commit's lines came from, and that file before the commit, which git
/// prints together.
struct File {
    path: String,
    path_bytes: Option<Vec<u8>>,
    before: Option<FileAtCommit>,
}

/// The fields between a header and its line's text, by the name git gives each. A
/// newer git may add some Trunk does not know.
struct Fields<'a>(HashMap<&'a [u8], &'a [u8]>);

impl<'a> Fields<'a> {
    /// Reads `lines` past the text that ends the fields.
    fn read(lines: &mut impl Iterator<Item = &'a [u8]>) -> Result<Self, TrunkError> {
        let mut fields = HashMap::new();
        for line in lines {
            if line.first() == Some(&b'\t') {
                return Ok(Self(fields));
            }

            let (name, value) = split_at_space(line);
            fields.insert(name, value.unwrap_or_default());
        }

        Err(malformed("a line ends before its text"))
    }

    /// The commit's details, which git prints the first time a commit appears.
    fn commit(&self) -> Result<Option<BlameCommit>, TrunkError> {
        if !self.0.contains_key(&b"author"[..]) {
            return Ok(None);
        }

        Ok(Some(BlameCommit {
            summary: self.detail("summary")?,
            author_name: self.detail("author")?,
            author_email: self.email("author-mail")?,
            author_timestamp: self.timestamp("author-time")?,
            committer_name: self.detail("committer")?,
            committer_email: self.email("committer-mail")?,
            committer_timestamp: self.timestamp("committer-time")?,
            boundary: false,
        }))
    }

    fn detail(&self, name: &str) -> Result<String, TrunkError> {
        self.0
            .get(name.as_bytes())
            .map(|value| String::from_utf8_lossy(value).into_owned())
            .ok_or_else(|| malformed(&format!("a commit's details lack its {name}")))
    }

    fn email(&self, name: &str) -> Result<String, TrunkError> {
        let field = self.detail(name)?;

        Ok(field
            .strip_prefix('<')
            .and_then(|inner| inner.strip_suffix('>'))
            .map_or_else(|| field.clone(), str::to_owned))
    }

    fn timestamp(&self, name: &str) -> Result<i64, TrunkError> {
        let field = self.detail(name)?;

        field
            .parse()
            .map_err(|_| malformed(&format!("a time is not a number: {field}")))
    }

    fn file(&self) -> Result<Option<File>, TrunkError> {
        let Some(name) = self.0.get(&b"filename"[..]) else {
            return Ok(None);
        };

        let (path, path_bytes) = display_git_path(&unquote(name).map_err(malformed)?);
        let before = self
            .0
            .get(&b"previous"[..])
            .map(|field| previous(field))
            .transpose()?;

        Ok(Some(File {
            path,
            path_bytes,
            before,
        }))
    }

    fn credit(&self) -> Credit {
        if self.0.contains_key(&b"unblamable"[..]) {
            Credit::Unblamable
        } else if self.0.contains_key(&b"ignored"[..]) {
            Credit::PassedOverIgnored
        } else {
            Credit::Changed
        }
    }
}

/// The file a `previous` line names, by a commit and the file's path in it.
fn previous(field: &[u8]) -> Result<FileAtCommit, TrunkError> {
    let (commit, path) = split_at_space(field);
    let path = path.ok_or_else(|| malformed("a previous line names no path"))?;
    let commit = std::str::from_utf8(commit)
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| malformed("a previous line names no commit"))?;
    let (path, path_bytes) = display_git_path(&unquote(path).map_err(malformed)?);

    Ok(FileAtCommit {
        commit,
        path,
        path_bytes,
    })
}

/// What stands before the first space of `line`, and what stands after it.
fn split_at_space(line: &[u8]) -> (&[u8], Option<&[u8]>) {
    line.iter()
        .position(|byte| *byte == b' ')
        .map_or((line, None), |at| (&line[..at], Some(&line[at + 1..])))
}

fn malformed(what: &str) -> TrunkError {
    TrunkError::new(
        Code::BlameOutput,
        format!("git blame printed output Trunk cannot read: {what}."),
    )
}

#[cfg(test)]
mod tests;
