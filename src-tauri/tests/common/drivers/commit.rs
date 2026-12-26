use trunk_git::error::TrunkError;
use trunk_git::operation::commit::{self, AmendMessage, NewMessage};
use trunk_lib::commands::commit::HeadCommitMessage;
use trunk_lib::user_git;

use crate::common::context::TestContext;

impl TestContext {
    pub(crate) fn create_commit(
        &self,
        subject: &str,
        body: Option<&str>,
    ) -> Result<(), TrunkError> {
        commit::create(&self.repo(), &message(subject, body), user_git::command)
    }

    pub(crate) fn amend_commit(&self, subject: &str, body: Option<&str>) -> Result<(), TrunkError> {
        commit::amend(
            &self.repo(),
            self.id_of("HEAD"),
            &AmendMessage::Replace(message(subject, body)),
            user_git::command,
        )
    }

    pub(crate) fn get_head_commit_message(&self) -> Result<HeadCommitMessage, TrunkError> {
        HeadCommitMessage::read(&self.repo())
    }
}

fn message(subject: &str, body: Option<&str>) -> NewMessage {
    NewMessage {
        subject: subject.to_owned(),
        body: body.map(str::to_owned),
    }
}
