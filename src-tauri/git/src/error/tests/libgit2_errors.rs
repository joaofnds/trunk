use crate::error::TrunkError;

pub(super) fn converted(code: git2::ErrorCode) -> TrunkError {
    git2::Error::new(code, git2::ErrorClass::Reference, "boom").into()
}
