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
fn the_fetch_an_older_trunk_asks_for_is_not_a_gui_launch() {
    assert_eq!(
        Launch::of(&argv(&["trunk", "--background-fetch-worker"])),
        Launch::FetchForOlderTrunk
    );
}

#[test]
fn every_cli_word_is_a_cli_launch() {
    let elsewhere: Vec<&str> = Launch::CLI_WORDS
        .into_iter()
        .filter(|word| {
            let args = argv(&["trunk", word]);

            Launch::of(&args) != Launch::Cli(&args)
        })
        .collect();

    assert_eq!(elsewhere, Vec::<&str>::new());
}
