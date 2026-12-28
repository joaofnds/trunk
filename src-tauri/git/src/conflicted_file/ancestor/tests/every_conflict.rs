use super::ancestors::ancestors_in;
use crate::conflicted_file::tests::generated_files::GeneratedFiles;
use crate::conflicted_file::tests::git_merges::merge;
use crate::conflicted_file::{DEFAULT_MARKER_SIZE, Sides, regions};

/// Each line of the base is numbered, since a line that repeats can pair with either of
/// its copies and git and this lookup may then pick different ones.
pub(super) fn assert_every_conflict_finds_the_base_git_writes_in_it() {
    let mut generated = GeneratedFiles::from_seed(11);
    for case in 0..2_000 {
        let lines: Vec<String> = generated
            .file()
            .iter()
            .enumerate()
            .map(|(at, line)| format!("{at}{line}"))
            .collect();
        let ours = generated.edited(&lines) + "\n";
        let theirs = generated.edited(&lines) + "\n";
        let ancestor = generated.text(&lines) + "\n";
        let working = merge(&ancestor, &ours, &theirs, |options| {
            options.style_diff3(true);
        });
        let sides = Sides {
            ours: &ours,
            theirs: &theirs,
        };
        let regions = regions(sides, &working, DEFAULT_MARKER_SIZE).unwrap();

        let found: Vec<_> = ancestors_in(&regions, &ancestor)
            .into_iter()
            .map(Option::unwrap)
            .collect();

        assert_eq!(
            found,
            bases_git_wrote(&working),
            "case {case}: base {ancestor:?} ours {ours:?} theirs {theirs:?} working {working:?}"
        );
    }
}

fn bases_git_wrote(working: &str) -> Vec<Vec<&str>> {
    working
        .split("||||||| file\n")
        .skip(1)
        .filter_map(|rest| rest.split_once("=======\n"))
        .map(|(base, _)| base.split_terminator('\n').collect())
        .collect()
}
