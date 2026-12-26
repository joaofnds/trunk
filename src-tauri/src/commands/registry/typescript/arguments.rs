mod sent_arguments;

use super::generated_file::GeneratedFile;
use sent_arguments::written_from_the_rust_commands;

#[test]
fn the_frontend_sends_every_command_the_arguments_it_takes() {
    let file = GeneratedFile {
        name: "command-arguments.ts",
        contents: written_from_the_rust_commands(),
    };

    file.assert_is_current();
}
