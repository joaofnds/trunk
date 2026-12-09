//! What a server answers about the machine it runs on, asked by a window on another
//! machine before it opens any repository there.

use std::path::Path;

use serde::Deserialize;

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
) -> Result<Vec<String>, String> {
    activity
        .spawn_blocking(|| {
            recent_repositories_in(&trunk_review::reviewdb::data_dir_for(
                crate::app_identity::RELEASED,
            ))
        })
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
}
