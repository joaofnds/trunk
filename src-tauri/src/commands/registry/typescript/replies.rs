use super::answered_replies::written_from_the_rust_types;
use super::generated_file::GeneratedFile;

#[test]
fn the_frontend_reads_every_reply_as_its_command_answers_it() {
    let file = GeneratedFile {
        name: "command-replies.ts",
        contents: written_from_the_rust_types(),
    };

    file.assert_is_current();
}
