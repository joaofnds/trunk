use crate::common::context::TestContext;
use trunk_git::error::TrunkError;
use trunk_git::repository::user_name;
use trunk_lib::commands::commit::HeadCommitMessage;
use trunk_lib::operation::commit::{self, AmendMessage, NewMessage};

impl TestContext {
    pub(crate) fn create_commit(
        &self,
        subject: &str,
        body: Option<&str>,
    ) -> Result<(), TrunkError> {
        commit::create(&self.repo(), &message(subject, body))
    }

    pub(crate) fn amend_commit(&self, subject: &str, body: Option<&str>) -> Result<(), TrunkError> {
        let head = self.resolve_ref("HEAD").expect("HEAD did not resolve");
        self.amend_commit_on(&head, subject, body)
    }

    pub(crate) fn amend_commit_on(
        &self,
        expected_head: &str,
        subject: &str,
        body: Option<&str>,
    ) -> Result<(), TrunkError> {
        commit::amend(
            &self.repo(),
            expected_head.parse()?,
            &AmendMessage::Replace(message(subject, body)),
        )
    }

    pub(crate) fn amend_commit_keeping_message(&self) -> Result<(), TrunkError> {
        let head = self.resolve_ref("HEAD").expect("HEAD did not resolve");
        commit::amend(&self.repo(), head.parse()?, &AmendMessage::Keep)
    }

    pub(crate) fn get_head_commit_message(&self) -> Result<HeadCommitMessage, TrunkError> {
        HeadCommitMessage::read(&self.repo())
    }

    pub(crate) fn get_user_name(&self) -> Result<Option<String>, TrunkError> {
        user_name(&self.repo())
    }
}

fn message(subject: &str, body: Option<&str>) -> NewMessage {
    NewMessage {
        subject: subject.to_owned(),
        body: body.map(str::to_owned),
    }
}

pub(crate) fn commit_what_is_staged(repo: &git2::Repository) {
    let tree = repo
        .find_tree(repo.index().unwrap().write_tree().unwrap())
        .unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let writer = git2::Signature::now("Other writer", "other@example.com").unwrap();
    repo.commit(
        Some("HEAD"),
        &writer,
        &writer,
        "Committed meanwhile",
        &tree,
        &[&parent],
    )
    .unwrap();
}
