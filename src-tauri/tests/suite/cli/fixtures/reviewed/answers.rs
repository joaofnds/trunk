use serde_json::Value;
use trunk_review::reviewdb::ids::ThreadId;

use crate::cli::fixtures::binary::{printed, review_cli};
use crate::cli::fixtures::reviewed::Reviewed;

const NOBODYS_ID: &str = "ZZZZZZZZ";

impl Reviewed {
    pub(crate) fn printed_by(&self, args: &[&str]) -> String {
        printed(review_cli(&self.ctx, args))
    }

    pub(crate) fn printed_as_json_by(&self, args: &[&str]) -> Vec<Value> {
        self.printed_by(args)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The line `threads` prints for that thread.
    pub(crate) fn index_line_of(&self, thread: &ThreadId) -> String {
        self.printed_by(&["threads", self.sent.as_str()])
            .lines()
            .find(|line| line.contains(thread.as_str()))
            .unwrap()
            .to_owned()
    }

    /// What the command says instead of printing anything. It ends in 1, since 2 is for a
    /// command it could not read.
    pub(crate) fn refusal_of(&self, args: &[&str]) -> String {
        let answer = review_cli(&self.ctx, args);
        let refusal = String::from_utf8(answer.stderr).unwrap();
        assert_eq!(answer.status.code(), Some(1), "{refusal}");
        assert_eq!(String::from_utf8(answer.stdout).unwrap(), "");

        refusal
    }

    /// Whoever asks must not learn that the store holds something they were not sent.
    pub(crate) fn assert_answered_as_nobodys(&self, id: &str, args: &[&str]) {
        let about_nobodys: Vec<&str> = args
            .iter()
            .map(|arg| if *arg == id { NOBODYS_ID } else { arg })
            .collect();

        assert_eq!(
            self.refusal_of(args).replace(id, NOBODYS_ID),
            self.refusal_of(&about_nobodys)
        );
    }
}
