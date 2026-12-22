use super::*;

fn prefs(json: &str) -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join("trunk-prefs.json"), json).unwrap();
    data
}

#[test]
fn the_recent_repositories_are_the_paths_the_recent_picker_lists_in_its_order() {
    let data = prefs(
        r#"{"recent_repos":[
                {"name":"trunk","path":"/Users/ada/code/trunk"},
                {"name":"atlas","path":"/Users/ada/code/atlas"}
            ],"theme":"dark"}"#,
    );

    assert_eq!(
        recent_repositories_in(data.path()),
        ["/Users/ada/code/trunk", "/Users/ada/code/atlas"]
    );
}

#[test]
fn the_recent_repositories_leave_out_the_ones_on_other_machines() {
    let data = prefs(
        r#"{"recent_repos":[
                {"name":"atlas on delta","path":"tailnet://delta/Users/ada/code/atlas"},
                {"name":"trunk","path":"/Users/ada/code/trunk"}
            ]}"#,
    );

    assert_eq!(
        recent_repositories_in(data.path()),
        ["/Users/ada/code/trunk"]
    );
}

#[test]
fn a_machine_whose_trunk_kept_no_preferences_has_no_recent_repositories() {
    let data = tempfile::tempdir().unwrap();

    assert_eq!(recent_repositories_in(data.path()), Vec::<String>::new());
}

#[test]
fn unreadable_preferences_list_no_recent_repositories_and_stay_as_they_are() {
    let data = prefs("{not json");

    let listed = recent_repositories_in(data.path());

    assert_eq!(listed, Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(data.path().join("trunk-prefs.json")).unwrap(),
        "{not json"
    );
}

#[test]
fn an_entry_that_is_not_a_recent_repository_is_left_out() {
    let data =
        prefs(r#"{"recent_repos":[{"name":"no path"},7,{"name":"ok","path":"/Users/ada/ok"}]}"#);

    assert_eq!(recent_repositories_in(data.path()), ["/Users/ada/ok"]);
}

mod a_folder {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use super::super::{Entry, Folder, folder_in};

    /// A home folder to list in, made fresh for one test, held by the path the
    /// file system gives it, as a listing answers it.
    struct Home {
        _made: tempfile::TempDir,
        path: PathBuf,
    }

    impl Home {
        fn new() -> Self {
            let made = tempfile::tempdir().unwrap();
            let path = made.path().canonicalize().unwrap();
            Self { _made: made, path }
        }

        fn path(&self) -> &Path {
            &self.path
        }

        /// The absolute path of `relative` in this home.
        fn at(&self, relative: &str) -> String {
            self.path().join(relative).to_string_lossy().into_owned()
        }

        /// Makes the folder `relative`, last changed at `seconds` past the epoch.
        fn folder(&self, relative: &str, seconds: u64) -> PathBuf {
            let made = self.path().join(relative);
            std::fs::create_dir_all(&made).unwrap();
            changed_at(&made, seconds);
            made
        }

        /// Makes the folder `relative` a repository, as a clone or a linked
        /// worktree (whose `.git` is a file) is one.
        fn repository(&self, relative: &str, git: Git, seconds: u64) {
            let made = self.path().join(relative);
            std::fs::create_dir_all(&made).unwrap();
            match git {
                Git::Folder => std::fs::create_dir(made.join(".git")).unwrap(),
                Git::File => std::fs::write(made.join(".git"), "gitdir: /x").unwrap(),
            }
            changed_at(&made, seconds);
        }

        fn file(&self, relative: &str) {
            std::fs::write(self.path().join(relative), "").unwrap();
        }

        fn list(&self, asked: Option<&str>) -> Result<Folder, trunk_git::error::TrunkError> {
            folder_in(asked, self.path())
        }
    }

    enum Git {
        Folder,
        File,
    }

    fn changed_at(folder: &Path, seconds: u64) {
        std::fs::File::open(folder)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    fn entry(name: &str, seconds: u64) -> Entry {
        Entry {
            name: name.into(),
            repository: false,
            hidden: false,
            modified: seconds,
        }
    }

    fn entries(mut folder: Folder) -> Vec<Entry> {
        folder.entries.sort_by(|a, b| a.name.cmp(&b.name));
        folder.entries
    }

    #[test]
    fn lists_its_subfolders_with_when_each_last_changed_and_none_of_its_files() {
        let home = Home::new();
        home.folder("code/atlas", 1_700_000_000);
        home.folder("code/trunk", 1_800_000_000);
        home.file("code/notes.txt");

        let listed = home.list(Some(&home.at("code"))).unwrap();

        assert_eq!(
            entries(listed),
            [entry("atlas", 1_700_000_000), entry("trunk", 1_800_000_000)]
        );
    }

    #[test]
    fn marks_a_subfolder_holding_a_git_folder_or_file_as_a_repository() {
        let home = Home::new();
        home.repository("code/clone", Git::Folder, 1);
        home.repository("code/worktree", Git::File, 2);
        home.folder("code/plain", 3);

        let listed = home.list(Some(&home.at("code"))).unwrap();

        assert_eq!(
            entries(listed),
            [
                Entry {
                    repository: true,
                    ..entry("clone", 1)
                },
                entry("plain", 3),
                Entry {
                    repository: true,
                    ..entry("worktree", 2)
                },
            ]
        );
    }

    #[test]
    fn marks_a_subfolder_whose_name_starts_with_a_dot_as_hidden() {
        let home = Home::new();
        home.folder(".t3", 1);

        let listed = home.list(Some(&home.at(""))).unwrap();

        assert_eq!(
            entries(listed),
            [Entry {
                hidden: true,
                ..entry(".t3", 1)
            }]
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn marks_a_subfolder_carrying_the_hidden_flag_as_hidden() {
        let home = Home::new();
        let library = home.folder("Library", 1);
        let flagged = std::process::Command::new("chflags")
            .arg("hidden")
            .arg(&library)
            .status()
            .unwrap();
        assert!(flagged.success());
        changed_at(&library, 1);

        let listed = home.list(Some(&home.at(""))).unwrap();

        assert_eq!(
            entries(listed),
            [Entry {
                hidden: true,
                ..entry("Library", 1)
            }]
        );
    }

    #[test]
    fn leaves_unmarked_the_folders_macos_asks_the_user_before_reading() {
        let home = Home::new();
        home.repository("Desktop", Git::Folder, 1);
        home.repository("Documents", Git::Folder, 2);
        home.repository("Downloads", Git::Folder, 3);
        home.repository("Library/Mobile Documents", Git::Folder, 5);
        home.folder("Library", 4);

        let at_home = home.list(Some(&home.at(""))).unwrap();
        let in_library = home.list(Some(&home.at("Library"))).unwrap();

        assert_eq!(
            (entries(at_home), entries(in_library)),
            (
                vec![
                    entry("Desktop", 1),
                    entry("Documents", 2),
                    entry("Downloads", 3),
                    entry("Library", 4)
                ],
                vec![entry("Mobile Documents", 5)]
            )
        );
    }

    #[test]
    fn leaves_unmarked_the_folders_macos_asks_about_however_home_is_spelled() {
        let home = Home::new();
        home.repository("Documents", Git::Folder, 2);
        home.folder("code", 1);

        let listed = home
            .list(Some(&format!("{}/code/..", home.at(""))))
            .unwrap();

        assert_eq!(entries(listed), [entry("Documents", 2), entry("code", 1)]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn leaves_unmarked_the_folders_macos_asks_about_when_home_is_spelled_in_capitals() {
        let home = Home::new();
        home.repository("Documents", Git::Folder, 2);

        let listed = home.list(Some(&home.at("").to_uppercase())).unwrap();

        assert_eq!(
            (listed.path.clone(), entries(listed)),
            (
                home.path().to_string_lossy().into_owned(),
                vec![entry("Documents", 2)]
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn lists_a_link_into_a_folder_macos_asks_about_as_it_stands_without_following_it() {
        let home = Home::new();
        home.repository("Documents/atlas", Git::Folder, 1);
        std::os::unix::fs::symlink("Documents/../Documents/atlas", home.at("atlas")).unwrap();
        let linked = link_changed(&home.at("atlas"));

        let listed = home.list(Some(&home.at(""))).unwrap();

        let atlas = entries(listed).into_iter().find(|e| e.name == "atlas");
        assert_eq!(atlas, Some(entry("atlas", linked)));
    }

    #[cfg(unix)]
    #[test]
    fn lists_a_link_to_a_folder_elsewhere_as_that_folder_without_looking_into_it() {
        let home = Home::new();
        home.repository("code/atlas", Git::Folder, 1);
        std::os::unix::fs::symlink(home.at("code/atlas"), home.at("atlas")).unwrap();

        let listed = home.list(Some(&home.at(""))).unwrap();

        let atlas = entries(listed).into_iter().find(|e| e.name == "atlas");
        assert_eq!(atlas, Some(entry("atlas", 1)));
    }

    /// When the link at `path` itself last changed, not what it leads to.
    fn link_changed(path: &str) -> u64 {
        std::fs::symlink_metadata(path)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[test]
    fn says_where_it_is_and_whether_it_is_a_repository_itself() {
        let home = Home::new();
        home.repository("code/trunk", Git::Folder, 1);

        let listed = home.list(Some(&home.at("code/trunk"))).unwrap();

        assert_eq!(
            (listed.path, listed.repository),
            (home.at("code/trunk"), true)
        );
    }

    #[test]
    fn is_home_when_asked_for_by_a_tilde_with_or_without_its_slash() {
        let home = Home::new();
        let home_path = home.path().to_string_lossy().into_owned();

        let paths = (
            home.list(Some("~")).unwrap().path,
            home.list(Some("~/")).unwrap().path,
        );

        assert_eq!(paths, (home_path.clone(), home_path));
    }

    #[test]
    fn is_home_when_none_is_asked() {
        let home = Home::new();

        let listed = home.list(None).unwrap();

        assert_eq!(listed.path, home.path().to_string_lossy());
    }

    #[test]
    fn starting_with_a_tilde_is_read_from_home() {
        let home = Home::new();
        home.folder("code/trunk", 1);

        let listed = home.list(Some("~/code")).unwrap();

        assert_eq!(
            (listed.path, entries_named(listed.entries)),
            (home.at("code"), vec!["trunk".to_string()])
        );
    }

    fn entries_named(entries: Vec<Entry>) -> Vec<String> {
        entries.into_iter().map(|entry| entry.name).collect()
    }

    #[test]
    fn that_is_no_absolute_path_is_refused() {
        let home = Home::new();

        let listed = home.list(Some("code"));

        assert_eq!(
            listed.err().map(|error| error.message),
            Some("code is not a folder's full path".to_string())
        );
    }

    #[test]
    fn that_does_not_exist_says_so() {
        let home = Home::new();
        let gone = home.at("gone");

        let listed = home.list(Some(&gone));

        assert_eq!(
            listed.err().map(|error| error.message),
            Some(format!("{gone} does not exist"))
        );
    }

    #[test]
    fn that_is_a_file_says_it_is_no_folder() {
        let home = Home::new();
        home.file("notes.txt");
        let notes = home.at("notes.txt");

        let listed = home.list(Some(&notes));

        assert_eq!(
            listed.err().map(|error| error.message),
            Some(format!("{notes} is not a folder"))
        );
    }

    #[test]
    fn that_trunk_may_not_read_says_macos_may_ask_first() {
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);

        assert_eq!(
            super::super::unreadable("/Users/ada/Documents", &denied).message,
            "/Users/ada/Documents can't be read by Trunk there. macOS may ask on that Mac first"
        );
    }
}
