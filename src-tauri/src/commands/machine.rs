//! What a server answers about the machine it runs on, asked by a window on another
//! machine before it opens any repository there.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;
use trunk_git::environment::Environment;

/// The repositories this machine's Trunk lists in its recent picker, as paths here,
/// less the ones it opened on another machine.
///
/// They are read from the Trunk the user runs here, whichever build serves.
///
/// # Errors
///
/// Returns why when the read could not be run to its end.
#[tauri::command]
pub async fn recent_repositories(
    activity: crate::activity::Activity,
    environment: State<'_, Environment>,
) -> Result<Vec<String>, String> {
    let data = trunk_review::reviewdb::data_dir_for(crate::app_identity::RELEASED, &environment)
        .map_err(|error| error.message)?;

    activity
        .spawn_blocking(move || recent_repositories_in(&data))
        .await
        .map_err(|_| "Reading the recent repositories stopped unexpectedly".into())
}

/// What this side reads of the preferences file.
#[derive(Deserialize)]
struct Preferences {
    #[serde(default)]
    recent_repos: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Recent {
    path: String,
}

/// The recent repositories in the preferences in the data folder `data`. Preferences
/// that are missing or unreadable list none, and are left as they are, as the Trunk
/// that keeps them sets them aside itself.
fn recent_repositories_in(data: &Path) -> Vec<String> {
    let Ok(kept) = std::fs::read(data.join(super::prefs::PREFS_FILE)) else {
        return Vec::new();
    };
    let Ok(preferences) = serde_json::from_slice::<Preferences>(&kept) else {
        return Vec::new();
    };

    preferences
        .recent_repos
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<Recent>(entry).ok())
        .map(|recent| recent.path)
        .filter(|path| crate::machines::Name::parse(path).is_none())
        .collect()
}

/// The folder `folder` names here, home when it names none, with its subfolders, so a
/// window on another machine can find a repository this Trunk never opened.
///
/// # Errors
///
/// Returns why the folder could not be listed: it is no full path, it does not
/// exist, or it can't be read.
#[tauri::command]
pub async fn folder_entries(
    activity: crate::activity::Activity,
    folder: Option<String>,
    environment: State<'_, Environment>,
) -> Result<Folder, String> {
    let home = environment
        .path("HOME")
        .ok_or("This Mac has no home folder")?;

    activity
        .spawn_blocking(move || folder_in(folder.as_deref(), &home))
        .await
        .map_err(|_| "Listing the folder stopped unexpectedly".to_string())?
}

/// A folder on this machine, as a window on another machine browses it.
#[derive(Debug, Serialize)]
pub struct Folder {
    /// Its full path here.
    path: String,
    /// Whether it is a repository itself.
    repository: bool,
    /// Its subfolders, in no order.
    entries: Vec<Entry>,
}

/// A subfolder of a folder being browsed.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    name: String,
    /// Whether it holds a `.git` folder, or the `.git` file of a linked worktree.
    repository: bool,
    /// Whether Finder hides it.
    hidden: bool,
    /// When it last changed, in seconds since the Unix epoch.
    modified: u64,
}

/// The folders in home that macOS asks the user about before an app reads them. A
/// window on another machine lists them, but none is read until the user goes into
/// it, so listing home raises no prompt on a screen nobody watches.
const ASKED_ABOUT: [&str; 4] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Library/Mobile Documents",
];

/// The folder `asked`, home when none is asked, with its subfolders. `asked` is a
/// full path, or one that starts with `~`, read from `home`. The folder is answered
/// by the one path the file system gives it, however it was spelled, so the folders
/// macOS asks about are known by that path too.
fn folder_in(asked: Option<&str>, home: &Path) -> Result<Folder, String> {
    let spelled = match asked {
        None | Some("~") => home.to_path_buf(),
        Some(asked) => match asked.strip_prefix("~/") {
            Some(in_home) => home.join(in_home),
            None if asked.starts_with('/') => Path::new(asked).to_path_buf(),
            None => return Err(format!("{asked} is not a folder's full path")),
        },
    };
    let unread = |failed: std::io::Error| unreadable(&spelled.to_string_lossy(), &failed);
    let folder = spelled.canonicalize().map_err(unread)?;
    let read = std::fs::read_dir(&folder).map_err(unread)?;

    let home = home.canonicalize().unwrap_or_else(|_| home.to_path_buf());
    let asked_about: Vec<_> = ASKED_ABOUT.iter().map(|name| home.join(name)).collect();
    let entries = read
        .filter_map(Result::ok)
        .filter_map(|found| entry(&found, &folder, &asked_about))
        .collect();

    Ok(Folder {
        repository: holds_git(&folder),
        path: folder.to_string_lossy().into_owned(),
        entries,
    })
}

/// `found` in `folder` as an entry of the folder being browsed, `None` when it is no
/// folder. A link is never looked into. One that leads into a folder macOS asks
/// about is listed as it stands, with its own times, and not followed until the
/// user goes into it.
fn entry(found: &std::fs::DirEntry, folder: &Path, asked_about: &[PathBuf]) -> Option<Entry> {
    let path = found.path();
    let linked = found.file_type().ok()?.is_symlink();
    let metadata = if linked && leads_into(&path, folder, asked_about) {
        std::fs::symlink_metadata(&path).ok()?
    } else {
        let metadata = std::fs::metadata(&path).ok()?;
        if !metadata.is_dir() {
            return None;
        }
        metadata
    };
    let name = found.file_name().to_string_lossy().into_owned();

    Some(Entry {
        repository: !linked && !asked_about.contains(&path) && holds_git(&path),
        hidden: name.starts_with('.') || flagged_hidden(&metadata),
        modified: metadata
            .modified()
            .ok()
            .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs()),
        name,
    })
}

/// Whether the link at `link`, in `folder`, leads into one of `asked_about`, told
/// from what the link says alone, since following it would look inside. Letter case
/// is ignored, as the Mac's file system ignores it.
fn leads_into(link: &Path, folder: &Path, asked_about: &[PathBuf]) -> bool {
    let Ok(target) = std::fs::read_link(link) else {
        return false;
    };
    let mut led: Vec<String> = Vec::new();
    for part in folder.join(target).components() {
        match part {
            Component::RootDir | Component::Prefix(_) => led.clear(),
            Component::CurDir => {}
            Component::ParentDir => {
                led.pop();
            }
            Component::Normal(name) => led.push(name.to_string_lossy().to_lowercase()),
        }
    }

    asked_about.iter().any(|asked| {
        let asked: Vec<String> = asked
            .components()
            .filter_map(|part| match part {
                Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
                _ => None,
            })
            .collect();
        led.starts_with(&asked)
    })
}

fn holds_git(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder.join(".git")).is_ok()
}

#[cfg(target_os = "macos")]
fn flagged_hidden(metadata: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;

    metadata.st_flags() & libc::UF_HIDDEN != 0
}

#[cfg(not(target_os = "macos"))]
const fn flagged_hidden(_metadata: &std::fs::Metadata) -> bool {
    false
}

/// What a window is told when the folder `shown` could not be read.
fn unreadable(shown: &str, failed: &std::io::Error) -> String {
    match failed.kind() {
        std::io::ErrorKind::NotFound => format!("{shown} does not exist"),
        std::io::ErrorKind::NotADirectory => format!("{shown} is not a folder"),
        std::io::ErrorKind::PermissionDenied => {
            format!("{shown} can't be read by Trunk there. macOS may ask on that Mac first")
        }
        _ => format!("{shown} can't be read: {failed}"),
    }
}

#[cfg(test)]
mod tests {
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
        let data = prefs(
            r#"{"recent_repos":[{"name":"no path"},7,{"name":"ok","path":"/Users/ada/ok"}]}"#,
        );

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

            fn list(&self, asked: Option<&str>) -> Result<Folder, String> {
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
                listed.err(),
                Some("code is not a folder's full path".to_string())
            );
        }

        #[test]
        fn that_does_not_exist_says_so() {
            let home = Home::new();
            let gone = home.at("gone");

            let listed = home.list(Some(&gone));

            assert_eq!(listed.err(), Some(format!("{gone} does not exist")));
        }

        #[test]
        fn that_is_a_file_says_it_is_no_folder() {
            let home = Home::new();
            home.file("notes.txt");
            let notes = home.at("notes.txt");

            let listed = home.list(Some(&notes));

            assert_eq!(listed.err(), Some(format!("{notes} is not a folder")));
        }

        #[test]
        fn that_trunk_may_not_read_says_macos_may_ask_first() {
            let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);

            assert_eq!(
                super::super::unreadable("/Users/ada/Documents", &denied),
                "/Users/ada/Documents can't be read by Trunk there. macOS may ask on that Mac first"
            );
        }
    }
}
