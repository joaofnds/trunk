use super::{enclosing_repository, user_name, validate_and_open};
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::histories::one_commit;

#[test]
fn the_user_is_called_what_the_configuration_says() {
    let repository = TestRepository::new_empty();
    repository.set_config(&[("user.name", "Ada Lovelace")]);

    assert_eq!(
        user_name(&repository.repo()).unwrap().as_deref(),
        Some("Ada Lovelace")
    );
}

mod opening_a_folder {
    use super::*;

    #[test]
    fn opens_a_repository_at_its_working_tree() {
        let repository = one_commit();

        let opened = validate_and_open(repository.repo_path()).ok().unwrap();

        assert_eq!(opened.workdir(), repository.repo().workdir());
    }

    #[test]
    fn refuses_a_folder_that_is_no_repository() {
        let folder = tempfile::tempdir().unwrap();

        let refused = validate_and_open(folder.path()).err().unwrap();

        assert_eq!(refused.code, Code::NotAGitRepo);
        assert_eq!(
            refused.message,
            format!("There is no Git repository in {}", folder.path().display())
        );
    }

    #[test]
    fn says_when_the_folder_is_gone() {
        let parent = tempfile::tempdir().unwrap();
        let gone = parent.path().join("unplugged");

        let refused = validate_and_open(&gone).err().unwrap();

        assert_eq!(refused.code, Code::NotAGitRepo);
        assert_eq!(
            refused.message,
            format!("There is no folder at {}", gone.display())
        );
    }
}

mod the_repository_above_a_folder {
    use super::*;

    #[test]
    fn is_the_one_the_folder_lies_inside() {
        let repository = TestRepository::builder()
            .with_file("src/main.rs", "fn main() {}\n")
            .build();

        let enclosing = enclosing_repository(&repository.repo_path().join("src"));

        assert_eq!(enclosing, Some(repository.repo_path().to_path_buf()));
    }

    #[cfg(unix)]
    #[test]
    fn is_named_the_way_the_user_reached_it_through_a_link() {
        let repository = TestRepository::builder()
            .with_file("src/main.rs", "fn main() {}\n")
            .build();
        let links = tempfile::tempdir().unwrap();
        let link = links.path().join("project");
        std::os::unix::fs::symlink(repository.repo_path(), &link).unwrap();

        let enclosing = enclosing_repository(&link.join("src"));

        assert_eq!(enclosing, Some(link));
    }

    #[test]
    fn is_none_for_a_repository_s_own_root() {
        assert_eq!(enclosing_repository(one_commit().repo_path()), None);
    }

    #[test]
    fn is_none_for_a_folder_in_no_repository() {
        let folder = tempfile::tempdir().unwrap();

        assert_eq!(enclosing_repository(folder.path()), None);
    }
}
