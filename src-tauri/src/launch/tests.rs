use super::*;

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn a_bare_trunk_is_a_gui_launch() {
    assert_eq!(Launch::of(&argv(&["trunk"])), Launch::Gui);
}

#[test]
fn a_file_path_argument_is_a_gui_launch() {
    assert_eq!(Launch::of(&argv(&["trunk", "some.file"])), Launch::Gui);
}

#[test]
fn serve_is_a_serve_launch_carrying_what_follows_it() {
    let args = argv(&["trunk", "serve", "extra"]);

    assert_eq!(Launch::of(&args), Launch::Serve(&args[2..]));
}

#[test]
fn every_cli_word_is_a_cli_launch() {
    for word in Launch::CLI_WORDS {
        let args = argv(&["trunk", word]);
        assert_eq!(
            Launch::of(&args),
            Launch::Cli(&args),
            "{word} must route to the CLI"
        );
    }
}
