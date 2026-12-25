use crate::commands::{Declared, declared_commands};

use crate::classification::fixtures::invokes::functions_given_the_invoke;
use crate::classification::fixtures::parameters::named_strings;

#[test]
fn the_command_scan_reads_a_command_past_its_other_attributes_and_its_visibility() {
    let source = r#"
        #[tauri::command]
        pub async fn in_the_open(path: String) {}

        #[tauri::command(rename_all = "snake_case")]
        #[allow(clippy::unused_async)]
        pub(crate) fn behind_an_attribute() {}

        macro_rules! declare {
            () => {
                #[tauri::command]
                async fn in_a_macro() {}
            };
        }
    "#;

    let found = declared_commands(source);

    let declared = |name: &str, is_async, parameters: &[&str]| {
        Ok(Declared {
            name: name.into(),
            is_async,
            parameters: named_strings(parameters),
            reply: "()".into(),
        })
    };
    assert_eq!(
        found,
        [
            declared("in_the_open", true, &["path"]),
            declared("behind_an_attribute", false, &[]),
            declared("in_a_macro", true, &[]),
        ]
    );
}

#[test]
fn the_command_scan_reads_the_name_and_the_type_of_each_parameter() {
    let source = r"
        #[tauri::command]
        pub async fn generic<R: Runtime>(
            activity: crate::activity::Activity,
            path: String,
            file_paths: Vec<String>,
            state: State<'_, RepoState>,
            app: AppHandle<R>,
        ) -> Result<(), String> {}
    ";

    let found = declared_commands(source);

    let [Ok(command)] = found.as_slice() else {
        panic!("{found:?}");
    };

    let read: Vec<(&str, &str)> = command
        .parameters
        .iter()
        .map(|parameter| (parameter.name.as_str(), parameter.written.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("activity", "crate::activity::Activity"),
            ("path", "String"),
            ("file_paths", "Vec<String>"),
            ("state", "State<'_,RepoState>"),
            ("app", "AppHandle<R>"),
        ]
    );
}

#[test]
fn the_command_scan_reads_what_a_command_answers_with() {
    let source = r"
        #[tauri::command]
        pub async fn nothing(path: String) {}

        #[tauri::command]
        pub fn infallible() -> crate::fonts::Font { todo!() }

        #[tauri::command]
        pub async fn fallible() -> Result<HashMap<String, Font>, String> { todo!() }
    ";

    let found = declared_commands(source);

    let replies: Vec<&str> = found
        .iter()
        .map(|command| command.as_ref().unwrap().reply.as_str())
        .collect();
    assert_eq!(
        replies,
        ["()", "crate::fonts::Font", "HashMap<String,Font>"]
    );
}

#[test]
fn the_command_scan_reports_a_command_attribute_it_cannot_read() {
    let source = "#[tauri::command] static NOT_A_FUNCTION: u8 = 0;";

    let found = declared_commands(source);

    assert!(matches!(found.as_slice(), [Err(_)]), "{found:?}");
}

#[test]
fn the_command_scan_reports_a_command_answered_under_another_name() {
    let source = r#"#[tauri::command(rename = "another_name")] async fn renamed() {}"#;

    let found = declared_commands(source);

    assert!(matches!(found.as_slice(), [Err(_)]), "{found:?}");
}

#[test]
fn the_by_hand_scan_reads_each_function_that_takes_the_whole_invoke() {
    let source = r"
        pub(crate) fn by_hand<R: Runtime>(invoke: Invoke<R>) -> bool { true }
        fn takes_the_body(body: InvokeBody) {}
        fn holds_a_handler(handler: fn(Invoke<Wry>) -> bool) {}
        mod inner { fn nested(invoke: tauri::ipc::Invoke<Wry>) -> bool { true } }
    ";

    let found = functions_given_the_invoke(source);

    assert_eq!(found, ["by_hand", "nested"]);
}

#[test]
fn the_command_scan_skips_the_command_attribute_of_an_argument_parser() {
    let source = r#"
        #[derive(clap::Parser)]
        #[command(name = "trunk")]
        struct Arguments {
            #[command(subcommand)]
            verb: Verb,
        }
    "#;

    let found = declared_commands(source);

    assert_eq!(found, []);
}
