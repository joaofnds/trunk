mod entries;
mod home;

use super::Entry;
use entries::{entries, entries_named, entry, link_changed};
#[cfg(target_os = "macos")]
use home::changed_at;
use home::{Git, Home};

#[test]
fn lists_its_subfolders_with_when_each_last_changed_and_none_of_its_files() {
    let home = Home::new();
    home.folder("code/atlas", 1_700_000_000);
    home.folder("code/trunk", 1_800_000_000);
    home.file("code/notes.txt");

    let listed = home.list(&home.at("code")).unwrap();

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

    let listed = home.list(&home.at("code")).unwrap();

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

    let listed = home.list(&home.at("")).unwrap();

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

    let listed = home.list(&home.at("")).unwrap();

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

    let at_home = home.list(&home.at("")).unwrap();
    let in_library = home.list(&home.at("Library")).unwrap();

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

    let listed = home.list(&format!("{}/code/..", home.at(""))).unwrap();

    assert_eq!(entries(listed), [entry("Documents", 2), entry("code", 1)]);
}

#[cfg(target_os = "macos")]
#[test]
fn leaves_unmarked_the_folders_macos_asks_about_when_home_is_spelled_in_capitals() {
    let home = Home::new();
    home.repository("Documents", Git::Folder, 2);

    let listed = home.list(&home.at("").to_uppercase()).unwrap();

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

    let listed = home.list(&home.at("")).unwrap();

    let atlas = entries(listed)
        .into_iter()
        .find(|entry| entry.name == "atlas");
    assert_eq!(atlas, Some(entry("atlas", linked)));
}

#[cfg(unix)]
#[test]
fn lists_a_link_to_a_folder_elsewhere_as_that_folder_without_looking_into_it() {
    let home = Home::new();
    home.repository("code/atlas", Git::Folder, 1);
    std::os::unix::fs::symlink(home.at("code/atlas"), home.at("atlas")).unwrap();

    let listed = home.list(&home.at("")).unwrap();

    let atlas = entries(listed)
        .into_iter()
        .find(|entry| entry.name == "atlas");
    assert_eq!(atlas, Some(entry("atlas", 1)));
}

#[test]
fn says_where_it_is_and_whether_it_is_a_repository_itself() {
    let home = Home::new();
    home.repository("code/trunk", Git::Folder, 1);

    let listed = home.list(&home.at("code/trunk")).unwrap();

    assert_eq!(
        (listed.path, listed.repository),
        (home.at("code/trunk"), true)
    );
}

#[test]
fn is_home_when_asked_for_by_a_tilde_with_or_without_its_slash() {
    let home = Home::new();
    let home_path = home.path().to_string_lossy().into_owned();

    let paths = (home.list("~").unwrap().path, home.list("~/").unwrap().path);

    assert_eq!(paths, (home_path.clone(), home_path));
}

#[test]
fn starting_with_a_tilde_is_read_from_home() {
    let home = Home::new();
    home.folder("code/trunk", 1);

    let listed = home.list("~/code").unwrap();

    assert_eq!(
        (listed.path, entries_named(listed.entries)),
        (home.at("code"), vec!["trunk".to_string()])
    );
}

#[test]
fn that_is_no_absolute_path_is_refused() {
    let home = Home::new();

    let listed = home.list("code");

    assert_eq!(
        listed.err().map(|error| error.message),
        Some("code is not a folder's full path".to_string())
    );
}

#[test]
fn that_does_not_exist_says_so() {
    let home = Home::new();
    let gone = home.at("gone");

    let listed = home.list(&gone);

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

    let listed = home.list(&notes);

    assert_eq!(
        listed.err().map(|error| error.message),
        Some(format!("{notes} is not a folder"))
    );
}

#[test]
fn that_trunk_may_not_read_says_macos_may_ask_first() {
    let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);

    assert_eq!(
        super::unreadable("/Users/ada/Documents", &denied).message,
        "Could not read /Users/ada/Documents. macOS may ask on that Mac first"
    );
}
