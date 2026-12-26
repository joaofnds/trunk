use super::fixture::{conflicted_between, is_conflicted, save, save_over};
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

fn with_the_attribute(attribute: &str) -> TestRepository {
    let repository = merge_stopped_on_a_conflict();
    repository.write(".gitattributes", format!("file.txt {attribute}\n"));

    repository
}

fn cleaned_by(command: &str) -> TestRepository {
    let repository = with_the_attribute("filter=chosen");
    repository.set_config(&[
        ("filter.chosen.clean", command),
        ("filter.chosen.required", "true"),
    ]);

    repository
}

mod line_endings {
    use super::*;

    #[test]
    fn stages_those_the_attributes_ask_for() {
        let repository = with_the_attribute("text eol=crlf");

        save(&repository, "file.txt", "chosen\r\n").unwrap();

        assert_eq!(repository.staged_content("file.txt"), "chosen\n");
        repository.assert_file_content("file.txt", "chosen\r\n");
    }

    #[test]
    fn stages_those_the_configuration_asks_for_where_no_attribute_does() {
        let repository = merge_stopped_on_a_conflict();
        repository.set_config(&[("core.autocrlf", "input")]);

        save(&repository, "file.txt", "chosen\r\n").unwrap();

        assert_eq!(repository.staged_content("file.txt"), "chosen\n");
    }

    /// Git converts none of a file already committed with carriage returns, since that would
    /// show every line as changed.
    #[test]
    fn keeps_the_carriage_returns_of_a_file_committed_with_them() {
        let repository =
            conflicted_between(["base\r\nsame\r\n", "ours\r\nsame\r\n", "theirs\r\nsame\r\n"]);
        repository.set_config(&[("core.autocrlf", "input")]);

        save(&repository, "file.txt", "both\r\nsame\r\n").unwrap();

        assert_eq!(repository.staged_content("file.txt"), "both\r\nsame\r\n");
    }

    #[test]
    fn refuses_one_git_could_not_restore_where_the_configuration_says_so() {
        let repository = merge_stopped_on_a_conflict();
        repository.set_config(&[("core.autocrlf", "true"), ("core.safecrlf", "true")]);

        let refused = save(&repository, "file.txt", "chosen\n").unwrap_err();

        assert_eq!(refused.code, Code::StageFailed);
        assert!(is_conflicted(&repository));
    }
}

#[test]
fn collapses_an_expanded_ident() {
    let repository = with_the_attribute("ident");

    save(&repository, "file.txt", "$Id: earlier $\n").unwrap();

    assert_eq!(repository.staged_content("file.txt"), "$Id$\n");
}

mod through_a_clean_filter {
    use super::*;

    #[test]
    fn stages_what_it_makes_of_the_draft() {
        let repository = cleaned_by("tr a-z A-Z");

        save(&repository, "file.txt", "approved\n").unwrap();

        assert_eq!(repository.staged_content("file.txt"), "APPROVED\n");
        repository.assert_file_content("file.txt", "approved\n");
    }

    #[test]
    fn takes_the_one_a_resolved_attributes_file_chooses_for_itself() {
        let repository = TestRepository::builder()
            .with_a_conflict_over(".gitattributes")
            .build();
        repository.set_config(&[("filter.upper.clean", "tr a-z A-Z")]);

        save(
            &repository,
            ".gitattributes",
            ".gitattributes filter=upper\n",
        )
        .unwrap();

        assert_eq!(
            repository.staged_content(".gitattributes"),
            ".GITATTRIBUTES FILTER=UPPER\n"
        );
    }

    #[test]
    fn keeps_what_it_stages_itself() {
        let repository = cleaned_by("GIT_INDEX_FILE=.git/index git add -- notes && cat");
        repository.write("notes", "independent");

        save(&repository, "file.txt", "chosen").unwrap();

        assert_eq!(repository.staged_content("notes"), "independent");
        assert_eq!(repository.staged_content("file.txt"), "chosen");
    }

    #[test]
    fn leaves_the_conflict_where_the_file_is_edited_meanwhile() {
        let repository = cleaned_by("printf 'new edit' > file.txt && cat");

        let refused = save(&repository, "file.txt", "chosen").unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
        assert_eq!(refused.working_revision, None);
        repository.assert_file_content("file.txt", "new edit");
        assert!(is_conflicted(&repository));
    }

    #[test]
    fn leaves_the_conflict_and_the_draft_where_it_fails() {
        let repository = cleaned_by("exit 1");

        let refused = save(&repository, "file.txt", "approved\n").unwrap_err();

        assert_eq!(refused.code, Code::StageFailed);
        assert!(is_conflicted(&repository));
        repository.assert_file_content("file.txt", "approved\n");
    }

    #[test]
    fn answers_no_revision_for_another_try_where_it_fails_having_edited_the_file() {
        let repository = cleaned_by("printf 'new edit' > file.txt; exit 1");

        let refused = save(&repository, "file.txt", "approved\n").unwrap_err();

        assert_eq!(refused.code, Code::ConflictChanged);
        assert_eq!(refused.working_revision, None);
    }

    #[test]
    fn stages_another_try_once_it_no_longer_fails() {
        let repository = cleaned_by("exit 1");
        let refused = save(&repository, "file.txt", "approved\n").unwrap_err();
        let revision = refused.working_revision.unwrap();
        repository.set_config(&[("filter.chosen.clean", "cat")]);

        save_over(&repository, "file.txt", "approved\n", &revision).unwrap();

        assert_eq!(repository.staged_content("file.txt"), "approved\n");
    }
}
