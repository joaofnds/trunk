use super::FollowedLines;
use crate::history::file_history::malformed;
use trunk_git::error::TrunkError;
use trunk_git::quoted_path::unquote;

pub(super) struct Patch {
    /// None where the commit added the file.
    pub(super) old_path: Option<Vec<u8>>,
    pub(super) new_path: Vec<u8>,
    pub(super) lines: Option<FollowedLines>,
}

impl Patch {
    /// The patch in `text`, which runs from the end of a commit's fields to the start
    /// of the next commit, or None where it holds none.
    ///
    /// Git's patch for the lines leaves out removed lines that lie past the range,
    /// so only what the commit left is read from it.
    pub(super) fn parse(text: &[u8]) -> Result<Option<Self>, TrunkError> {
        let mut old_path = None;
        let mut new_path = None;
        let mut hunks: Vec<Hunk> = Vec::new();
        let mut lines = None;
        for line in text.split(|byte| *byte == b'\n') {
            if let Some(header) = line.strip_prefix(b"@@ ") {
                hunks.push(Hunk::opening(header)?);
            } else if let Some(hunk) = hunks.last_mut() {
                if let Some(left) = hunk.read(line)? {
                    lines = Some(followed_with(lines, &left));
                }
            } else if let Some(field) = line.strip_prefix(b"--- ") {
                old_path = Some(Side::Old.path(field)?);
            } else if let Some(field) = line.strip_prefix(b"+++ ") {
                new_path = Some(Side::New.path(field)?);
            }
        }

        if !hunks.iter().all(Hunk::is_complete) {
            return Err(malformed(
                "a hunk holds more or fewer lines than its header counts",
            ));
        }

        match (old_path, new_path) {
            (None, None) => Ok(None),
            (Some(old_path), Some(Some(new_path))) => Ok(Some(Self {
                old_path,
                new_path,
                lines,
            })),
            _ => Err(malformed(
                "a commit's patch does not name the file on both sides",
            )),
        }
    }
}

struct Hunk {
    start: u32,
    count: u32,
    read: u32,
}

impl Hunk {
    fn opening(header: &[u8]) -> Result<Self, TrunkError> {
        let (start, count) = new_side(header)?;

        Ok(Self {
            start,
            count,
            read: 0,
        })
    }

    /// The line a hunk line says the commit left, or None where it says something else.
    fn read<'a>(&mut self, line: &'a [u8]) -> Result<Option<LeftLine<'a>>, TrunkError> {
        let (written, text) = match line.split_first() {
            Some((b'+', text)) => (true, text),
            Some((b' ', text)) => (false, text),
            Some((b'-' | b'\\', _)) | None => return Ok(None),
            Some(_) => return Err(malformed("a patch holds a line outside its hunks")),
        };
        let number = self.start + self.read;
        self.read += 1;

        Ok(Some(LeftLine {
            number,
            text,
            written,
        }))
    }

    const fn is_complete(&self) -> bool {
        self.read == self.count
    }
}

struct LeftLine<'a> {
    number: u32,
    text: &'a [u8],
    written: bool,
}

fn followed_with(lines: Option<FollowedLines>, left: &LeftLine<'_>) -> FollowedLines {
    match lines {
        Some(lines) if lines.written > 0 || !left.written => FollowedLines {
            written: lines.written + u32::from(left.written),
            ..lines
        },
        _ => FollowedLines {
            number: left.number,
            text: String::from_utf8_lossy(left.text).into_owned(),
            written: u32::from(left.written),
        },
    }
}

/// The first line and the count a hunk header gives for the file after the commit,
/// from the header past its opening `@@ `.
fn new_side(header: &[u8]) -> Result<(u32, u32), TrunkError> {
    let broken = || malformed("a hunk header does not say where its lines stand");
    let side = header
        .split(|byte| *byte == b' ')
        .find_map(|part| part.strip_prefix(b"+"))
        .ok_or_else(broken)?;
    let side = std::str::from_utf8(side).map_err(|_| broken())?;
    let (start, count) = side.split_once(',').unwrap_or((side, "1"));

    Ok((
        start.parse().map_err(|_| broken())?,
        count.parse().map_err(|_| broken())?,
    ))
}

#[derive(Clone, Copy)]
enum Side {
    Old,
    New,
}

impl Side {
    const fn prefix(self) -> &'static [u8] {
        match self {
            Self::Old => b"a/",
            Self::New => b"b/",
        }
    }

    /// The path this side of a patch names in `field`, or None for `/dev/null`.
    ///
    /// Git ends a path holding a space with a tab, and quotes one holding a byte that
    /// needs an escape, prefix and all.
    fn path(self, field: &[u8]) -> Result<Option<Vec<u8>>, TrunkError> {
        if field == b"/dev/null" {
            return Ok(None);
        }

        let field = field.strip_suffix(b"\t").unwrap_or(field);
        let named = unquote(field).map_err(malformed)?;
        let path = named
            .strip_prefix(self.prefix())
            .ok_or_else(|| malformed("a patch names a path without its side's prefix"))?;

        Ok(Some(path.to_vec()))
    }
}
