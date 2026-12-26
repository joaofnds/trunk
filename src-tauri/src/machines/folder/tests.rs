use super::*;
use serde_json::{Value, json};

fn listed(answer: Value) -> Folder {
    Folder::answered("m5p", Ok(Some(Ok(answer))))
}

fn folder(path: &str, entries: Value) -> Value {
    json!({ "path": path, "repository": false, "entries": entries })
}

fn subfolder(name: &str, modified: u64) -> Value {
    json!({ "name": name, "repository": false, "hidden": false, "modified": modified })
}

fn entry(path: &str, modified: u64) -> Entry {
    Entry {
        name: format!("tailnet://m5p{path}"),
        path: path.into(),
        repository: false,
        hidden: false,
        modified,
    }
}

fn entries_and_dropped(folder: Folder) -> (Vec<Entry>, usize) {
    let Folder::Listed {
        entries, dropped, ..
    } = folder
    else {
        panic!("expected a listed folder, got {folder:?}");
    };

    (entries, dropped)
}

#[test]
fn each_subfolder_is_named_on_its_machine_newest_first() {
    let answer = json!({
        "path": "/Users/ada/code",
        "repository": false,
        "entries": [
            { "name": "atlas", "repository": true, "hidden": false, "modified": 10 },
            { "name": ".cache", "repository": false, "hidden": true, "modified": 30 },
            { "name": "trunk", "repository": true, "hidden": false, "modified": 20 }
        ]
    });

    assert_eq!(
        listed(answer),
        Folder::Listed {
            name: "tailnet://m5p/Users/ada/code".into(),
            path: "/Users/ada/code".into(),
            repository: false,
            entries: vec![
                Entry {
                    hidden: true,
                    ..entry("/Users/ada/code/.cache", 30)
                },
                Entry {
                    repository: true,
                    ..entry("/Users/ada/code/trunk", 20)
                },
                Entry {
                    repository: true,
                    ..entry("/Users/ada/code/atlas", 10)
                },
            ],
            dropped: 0,
        }
    );
}

#[test]
fn a_folder_that_is_a_repository_says_so() {
    let answer = json!({ "path": "/Users/ada/code/trunk", "repository": true, "entries": [] });

    let Folder::Listed { repository, .. } = listed(answer) else {
        panic!("expected a listed folder");
    };

    assert!(repository);
}

#[test]
fn a_subfolder_in_the_root_is_one_slash_below_it() {
    let (entries, _) = entries_and_dropped(listed(folder("/", json!([subfolder("Users", 1)]))));

    assert_eq!(entries, [entry("/Users", 1)]);
}

#[test]
fn a_folder_written_with_a_trailing_slash_names_its_subfolders_with_one_slash() {
    let (entries, _) =
        entries_and_dropped(listed(folder("/Users/ada/", json!([subfolder("code", 1)]))));

    assert_eq!(entries, [entry("/Users/ada/code", 1)]);
}

#[test]
fn a_subfolder_whose_name_leads_out_or_breaks_a_line_or_that_is_malformed_is_dropped() {
    let answer = folder(
        "/Users/ada",
        json!([
            subfolder("..", 1),
            subfolder(".", 1),
            subfolder("a/b", 1),
            subfolder("", 1),
            subfolder("line\nbreak", 1),
            { "name": "no times" },
            7,
            subfolder("code", 1)
        ]),
    );

    assert_eq!(
        entries_and_dropped(listed(answer)),
        (vec![entry("/Users/ada/code", 1)], 7)
    );
}

#[test]
fn a_subfolder_whose_path_would_be_too_long_is_dropped() {
    let answer = folder(
        "/Users/ada",
        json!([subfolder(&"a".repeat(1024), 1), subfolder("code", 1)]),
    );

    assert_eq!(
        entries_and_dropped(listed(answer)),
        (vec![entry("/Users/ada/code", 1)], 1)
    );
}

#[test]
fn a_folder_past_its_cap_keeps_the_newest_and_counts_the_rest_as_dropped() {
    let subfolders: Vec<Value> = (0..5003).map(|n| subfolder(&format!("f{n}"), n)).collect();

    let (entries, dropped) = entries_and_dropped(listed(folder("/x", json!(subfolders))));

    assert_eq!(
        (
            entries.len(),
            entries.first().map(|e| e.path.as_str()),
            entries.last().map(|e| e.path.as_str()),
            dropped
        ),
        (5000, Some("/x/f5002"), Some("/x/f3"), 3)
    );
}

#[test]
fn a_folder_whose_path_would_name_another_machine_is_not_understood() {
    assert_eq!(
        listed(folder("-rex/Users/x", json!([]))),
        Folder::NotAnswered(NotAnswered::Failed {
            why: "it answered with something Trunk does not understand".into()
        })
    );
}

#[test]
fn an_answer_that_is_no_folder_is_not_understood() {
    assert_eq!(
        listed(json!(["/Users/ada"])),
        Folder::NotAnswered(NotAnswered::Failed {
            why: "it answered with something Trunk does not understand".into()
        })
    );
}

#[test]
fn a_question_with_no_answer_tells_the_window_why() {
    let shown = serde_json::to_string(&Folder::answered("m5p", Err(Refused::Lost))).unwrap();

    assert_eq!(shown, r#"{"kind":"not_connected"}"#);
}
