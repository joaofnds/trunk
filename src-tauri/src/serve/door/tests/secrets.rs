use super::SECRET;
use crate::serve::secret::Secret;

pub(super) fn secret() -> Secret {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("secret");
    std::fs::write(&path, SECRET).unwrap();

    Secret::read(&path).unwrap()
}
