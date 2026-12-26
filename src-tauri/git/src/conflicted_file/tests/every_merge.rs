use super::super::{Side, Sides, regions};
use super::generated_files::GeneratedFiles;
use super::git_merges::merge;
use super::regions::{MARKER_SIZE, pane, taking};

#[derive(Clone, Copy)]
pub(super) struct LineEndings {
    pub(super) in_the_index: fn(&str) -> String,
    pub(super) added_at_checkout: fn(&str) -> String,
}

pub(super) fn with_carriage_returns(text: &str) -> String {
    text.replace('\n', "\r\n")
}

pub(super) fn assert_every_merge_reads_back(line_endings: LineEndings) {
    let mut generated = GeneratedFiles::from_seed(7);
    for case in 0..2_000 {
        let lines = generated.file();
        let ours = (line_endings.in_the_index)(&generated.edited(&lines));
        let theirs = (line_endings.in_the_index)(&generated.edited(&lines));
        let base = (line_endings.in_the_index)(&generated.text(&lines));
        let style = case % 3;
        let working = (line_endings.added_at_checkout)(&merge(&base, &ours, &theirs, |options| {
            options.style_diff3(style == 1).style_zdiff3(style == 2);
        }));
        let favoring = |favor| {
            (line_endings.added_at_checkout)(&merge(&base, &ours, &theirs, |options| {
                options.favor(favor);
            }))
        };
        let on_disk = [&ours, &theirs].map(|side| (line_endings.added_at_checkout)(side));

        let regions = regions(
            Sides {
                ours: &on_disk[0],
                theirs: &on_disk[1],
            },
            &working,
            MARKER_SIZE,
        )
        .unwrap();

        let found = (
            [Side::Ours, Side::Theirs].map(|side| pane(&regions, side)),
            [Side::Ours, Side::Theirs].map(|side| taking(&regions, side)),
        );
        let wanted = (
            on_disk,
            [git2::FileFavor::Ours, git2::FileFavor::Theirs].map(favoring),
        );
        assert_eq!(
            found, wanted,
            "case {case}: base {base:?} ours {ours:?} theirs {theirs:?} working {working:?}"
        );
    }
}
