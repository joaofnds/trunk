use std::path::Path;
use std::process::Command;

use trunk_git::test_repo::fixture;

use super::Settings;

fn arguments_of(command: &Command) -> Vec<String> {
    command
        .get_args()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

macro_rules! choice_cases {
        ($($name:ident: $settings:expr => $chosen:expr,)*) => {$(
            #[test]
            fn $name() {
                let command = $settings.chosen().command(Path::new("/w/a.txt"), None);

                assert_eq!(arguments_of(&command)[2], $chosen);
            }
        )*};
    }

choice_cases! {
    git_editor_comes_before_every_other_setting: Settings {
        git_editor: Some("ed".into()),
        core_editor: Some("nano".into()),
        visual: Some("emacs".into()),
        editor: Some("vim".into()),
    } => "ed",
    core_editor_comes_before_the_environment: Settings {
        core_editor: Some("nano".into()),
        visual: Some("emacs".into()),
        editor: Some("vim".into()),
        ..Settings::default()
    } => "nano",
    visual_comes_before_editor: Settings {
        visual: Some("emacs".into()),
        editor: Some("vim".into()),
        ..Settings::default()
    } => "emacs",
    editor_is_the_last_setting_read: Settings {
        editor: Some("vim".into()),
        ..Settings::default()
    } => "vim",
    vi_opens_when_nothing_names_an_editor: Settings::default() => "vi",
}

macro_rules! line_cases {
        ($($name:ident: $editor:expr, $line:expr => $after_name:expr,)*) => {$(
            #[test]
            fn $name() {
                let settings = Settings { editor: Some($editor.into()), ..Settings::default() };

                let command = settings.chosen().command(Path::new("/w/a.txt"), $line);

                assert_eq!(arguments_of(&command)[3..], $after_name);
            }
        )*};
    }

line_cases! {
    vim_takes_the_line_as_a_plus_before_the_file: "vim", Some(12) => ["+12", "/w/a.txt"],
    neovim_takes_the_line_as_a_plus: "nvim", Some(12) => ["+12", "/w/a.txt"],
    vi_takes_the_line_as_a_plus: "vi", Some(12) => ["+12", "/w/a.txt"],
    emacs_takes_the_line_as_a_plus: "emacs -nw", Some(12) => ["+12", "/w/a.txt"],
    emacsclient_takes_the_line_as_a_plus: "emacsclient -t", Some(12) => ["+12", "/w/a.txt"],
    nano_takes_the_line_as_a_plus: "nano", Some(12) => ["+12", "/w/a.txt"],
    pico_takes_the_line_as_a_plus: "pico", Some(12) => ["+12", "/w/a.txt"],
    micro_takes_the_line_as_a_plus: "micro", Some(12) => ["+12", "/w/a.txt"],
    kakoune_takes_the_line_as_a_plus: "kak", Some(12) => ["+12", "/w/a.txt"],
    helix_takes_the_line_after_the_file: "hx", Some(12) => ["/w/a.txt:12"],
    vs_code_takes_the_line_after_the_file_it_goes_to: "code --wait", Some(12) => ["--goto", "/w/a.txt:12"],
    cursor_takes_the_line_as_vs_code_does: "cursor --wait", Some(12) => ["--goto", "/w/a.txt:12"],
    an_editor_named_by_its_path_is_known_by_its_name: "/opt/bin/nvim -u NONE", Some(12) => ["+12", "/w/a.txt"],
    an_editor_outside_the_table_opens_the_file_alone: "subl -w", Some(12) => ["/w/a.txt"],
    no_line_opens_the_file_alone: "vim", None => ["/w/a.txt"],
}

#[test]
fn the_editor_runs_through_the_shell_as_git_runs_it() {
    let settings = Settings {
        editor: Some("vim -f".into()),
        ..Settings::default()
    };

    let command = settings.chosen().command(Path::new("/w/a.txt"), None);

    assert_eq!(
        (command.get_program(), arguments_of(&command)),
        (
            "/bin/sh".as_ref(),
            vec![
                "-c".to_owned(),
                "vim -f \"$@\"".to_owned(),
                "vim -f".to_owned(),
                "/w/a.txt".to_owned()
            ]
        )
    );
}

#[test]
fn the_editor_receives_a_path_the_shell_would_read_as_one_argument_untouched() {
    let (dir, _repo) = fixture();
    let out = dir.path().join("out");
    let file = dir.path().join("a b $HOME 'q' \"d\".txt");
    let settings = Settings {
        editor: Some(format!("printf '%s|' >'{}'", out.display())),
        ..Settings::default()
    };

    let status = settings.chosen().command(&file, None).status().unwrap();

    assert_eq!(
        (status.success(), std::fs::read_to_string(&out).unwrap()),
        (true, format!("{}|", file.display()))
    );
}

#[test]
fn a_configuration_that_will_not_parse_is_its_error_rather_than_no_core_editor() {
    let (_dir, repo) = fixture();
    std::fs::write(repo.path().join("config"), "[core\n").unwrap();

    let settings = Settings::read(&repo, |_| None);

    assert!(
        matches!(&settings, Err(error) if error.class() == git2::ErrorClass::Config),
        "{settings:?}"
    );
}

#[test]
fn a_core_editor_that_is_not_utf8_is_its_error_rather_than_no_core_editor() {
    let (_dir, repo) = fixture();
    std::fs::write(repo.path().join("config"), b"[core]\n\teditor = \xff\n").unwrap();

    let settings = Settings::read(&repo, |_| None);

    assert!(settings.is_err(), "{settings:?}");
}

#[test]
fn no_core_editor_in_the_configuration_leaves_it_unset() {
    let (_dir, repo) = fixture();

    let settings = Settings::read(&repo, |_| None).unwrap();

    assert_eq!(settings, Settings::default());
}

#[test]
fn the_editor_setting_in_the_repository_is_core_editor_and_the_rest_come_from_the_environment() {
    let (_dir, repo) = fixture();
    repo.config()
        .unwrap()
        .set_str("core.editor", "nano")
        .unwrap();
    let environment = |name: &str| Some(format!("{name} value"));

    let settings = Settings::read(&repo, environment).unwrap();

    assert_eq!(
        settings,
        Settings {
            git_editor: Some("GIT_EDITOR value".into()),
            core_editor: Some("nano".into()),
            visual: Some("VISUAL value".into()),
            editor: Some("EDITOR value".into()),
        }
    );
}
