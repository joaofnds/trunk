use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

/// A file's bytes, only as many as the size it reports, as libgit2 reads its own files.
///
/// A repository someone else made can link one of its files to `/dev/zero`, which reports no
/// size and gives bytes without end.
///
/// # Errors
///
/// When the file will not open or read.
pub fn read_reported_size(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();

    let mut bytes = Vec::new();
    file.take(size).read_to_end(&mut bytes)?;

    Ok(bytes)
}
