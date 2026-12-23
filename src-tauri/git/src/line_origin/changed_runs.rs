use super::OriginOptions;
use crate::diff::new_diff_options;
use crate::error::TrunkError;

/// One run of changed lines between two versions, numbered as libgit2 numbers a
/// hunk: an empty side's start is the line before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hunk {
    pub(crate) old_start: u32,
    pub(crate) old_lines: u32,
    pub(crate) new_start: u32,
    pub(crate) new_lines: u32,
}

impl Hunk {
    /// The first old line the hunk covers, or the line after an empty side.
    pub(crate) const fn old_first(&self) -> u32 {
        first_line_of(self.old_start, self.old_lines)
    }

    /// The first new line the hunk covers, or the line after an empty side.
    pub(crate) const fn new_first(&self) -> u32 {
        first_line_of(self.new_start, self.new_lines)
    }
}

/// The hunks of the diff from `old` to `new` that the views draw, with no context
/// and no lines between hunks, so each hunk holds only changed lines.
pub(crate) fn hunks(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<Hunk>, TrunkError> {
    let mut opts = new_diff_options();
    opts.context_lines(0);
    opts.interhunk_lines(0);
    opts.force_text(true);
    opts.ignore_whitespace(options.ignore_whitespace);
    let patch = git2::Patch::from_buffers(old, None, new, None, Some(&mut opts))?;

    (0..patch.num_hunks())
        .map(|index| {
            let (hunk, _) = patch.hunk(index)?;
            Ok(Hunk {
                old_start: hunk.old_start(),
                old_lines: hunk.old_lines(),
                new_start: hunk.new_start(),
                new_lines: hunk.new_lines(),
            })
        })
        .collect()
}

/// The first line a hunk side covers. An empty side names the line before it.
const fn first_line_of(start: u32, lines: u32) -> u32 {
    if lines == 0 { start + 1 } else { start }
}

/// Lines as libgit2 counts them: a last line without a newline still counts.
pub(crate) fn line_count(text: &[u8]) -> u32 {
    let terminated = text.strip_suffix(b"\n").unwrap_or(text);
    let lines = if text.is_empty() {
        0
    } else {
        terminated.split(|byte| *byte == b'\n').count()
    };
    u32::try_from(lines).unwrap_or(u32::MAX)
}
