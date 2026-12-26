use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    /// What the command prints once it has done what it was asked.
    pub(crate) fn printed_by(&self, args: &[&str]) -> String {
        let answer = review_cli(&self.ctx, args);
        assert!(
            answer.status.success(),
            "{}",
            String::from_utf8_lossy(&answer.stderr)
        );

        String::from_utf8(answer.stdout).unwrap()
    }
}
