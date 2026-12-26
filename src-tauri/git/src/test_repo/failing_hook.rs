use super::TestRepository;
use crate::error::{Code, TrunkError};

const PRINTED: &str = "no git-lfs here";

impl TestRepository {
    /// Git runs the hook once everything is checked out.
    pub(crate) fn fail_after_each_checkout(&self) {
        self.install_hook("post-checkout", &format!("echo '{PRINTED}' >&2\nexit 2"));
    }
}

pub(crate) fn told_of_the_failed_hook() -> TrunkError {
    TrunkError::new(Code::PostCheckoutFailed, PRINTED)
}
