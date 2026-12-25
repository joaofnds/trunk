//! The comments git adds to a message it leaves for the user to edit. Each begins with
//! git's comment character, `#` unless the user chose another.

const CUT_LINE: &str = " ------------------------ >8 ------------------------\n";

/// `message` without the list of conflicted files git adds under one it could not commit.
/// Where the user has git clean messages up to a cut line, the list sits under that line,
/// which goes with it.
///
/// Any line above is the author's own, a subject such as `#123 fix the crash` included.
#[must_use]
pub fn without_conflict_list(message: &str) -> &str {
    let Some(list) = conflict_list(message) else {
        return message;
    };

    let above = &message[..list];
    let end = above
        .rfind(CUT_LINE)
        .map_or(list, |cut| line_start(above, cut));

    message[..end].trim_end()
}

/// Where the list starts, when `message` ends with one.
fn conflict_list(message: &str) -> Option<usize> {
    let title = message.rfind(" Conflicts:\n")?;
    let start = line_start(message, title);
    let comment = &message[start..title];
    let mut files = message[title..].lines().skip(1);
    let is_file = |line: &str| {
        line.strip_prefix(comment)
            .is_some_and(|path| path.starts_with('\t'))
    };

    (!comment.is_empty() && files.all(is_file)).then_some(start)
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |end| end + 1)
}

/// The messages of a squash, without the headings git writes over each. The first line is
/// always one, so what it begins with is what git comments with.
#[must_use]
pub fn without_squash_headings(message: &str) -> String {
    let comment = message.split(' ').next().unwrap_or_default();
    let messages: String = message
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(comment))
        .collect();

    messages.trim().to_owned()
}

#[cfg(test)]
mod tests;
