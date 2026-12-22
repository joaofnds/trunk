use super::{MergeRegion, ReadError, Side, Sides, regions, unmerged_regions};

const MARKER_SIZE: usize = 7;

fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

fn merged_output(regions: &[MergeRegion]) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match region {
            MergeRegion::Merged { merged_lines, .. } => merged_lines.as_slice(),
            MergeRegion::Conflict { .. } => &[],
        })
        .map(String::as_str)
        .collect();
    lines.join("\n")
}

/// A side's pane: its own lines beside what git merged, and its lines of each conflict.
fn pane(regions: &[MergeRegion], side: Side) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match (region, side) {
            (
                MergeRegion::Merged { ours_lines, .. } | MergeRegion::Conflict { ours_lines, .. },
                Side::Ours,
            ) => ours_lines.as_slice(),
            (
                MergeRegion::Merged { theirs_lines, .. }
                | MergeRegion::Conflict { theirs_lines, .. },
                Side::Theirs,
            ) => theirs_lines.as_slice(),
        })
        .map(String::as_str)
        .collect();
    lines.join("\n")
}

/// The file with every conflict resolved to `side`.
fn taking(regions: &[MergeRegion], side: Side) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match (region, side) {
            (MergeRegion::Merged { merged_lines, .. }, _) => merged_lines.as_slice(),
            (MergeRegion::Conflict { ours_lines, .. }, Side::Ours) => ours_lines.as_slice(),
            (MergeRegion::Conflict { theirs_lines, .. }, Side::Theirs) => theirs_lines.as_slice(),
        })
        .map(String::as_str)
        .collect();
    lines.join("\n")
}

/// A fixed-seed generator, so a failure names an input that reproduces.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    /// Lines drawn from a few that repeat, as braces and blank lines repeat in code.
    fn file(&mut self) -> Vec<String> {
        let len = 4 + self.below(24);
        (0..len).map(|_| self.line()).collect()
    }

    fn line(&mut self) -> String {
        ["a", "b", "c", "}", "", "d"][self.below(6)].to_owned()
    }

    fn edit(&mut self, base: &[String]) -> Vec<String> {
        let mut lines = base.to_vec();
        for _ in 0..=self.below(4) {
            let at = self.below(lines.len() + 1);
            match self.below(3) {
                0 if at < lines.len() => drop(lines.remove(at)),
                1 if at < lines.len() => lines[at] = format!("{}y", self.line()),
                _ => lines.insert(at, format!("{}x", self.line())),
            }
        }
        lines
    }

    /// Most files end in a newline, and a few do not.
    fn ends_in_newline(&mut self) -> bool {
        self.below(4) != 0
    }
}

fn text(lines: &[String], ends_in_newline: bool) -> String {
    let text = lines.join("\n");
    if ends_in_newline && !text.is_empty() {
        text + "\n"
    } else {
        text
    }
}

fn merge(
    base: &str,
    ours: &str,
    theirs: &str,
    configure: impl Fn(&mut git2::MergeFileOptions),
) -> String {
    fn input(content: &str) -> git2::MergeFileInput<'_> {
        let mut input = git2::MergeFileInput::new();
        input.content(content.as_bytes()).path("file");
        input
    }
    // git2 0.21's `merge_file` never initialises libgit2, which then fails with "no
    // error", and opening a config is one call that does.
    drop(git2::Config::new());
    let mut options = git2::MergeFileOptions::new();
    configure(&mut options);
    let result = git2::merge_file(
        &input(base),
        &input(ours),
        &input(theirs),
        Some(&mut options),
    )
    .unwrap();
    String::from_utf8(result.content().to_vec()).unwrap()
}

#[test]
fn every_merge_git_writes_reads_back_as_both_sides_and_both_resolutions() {
    let mut generator = Lcg(7);
    for case in 0..2_000 {
        let base = generator.file();
        let ours = text(&generator.edit(&base), generator.ends_in_newline());
        let theirs = text(&generator.edit(&base), generator.ends_in_newline());
        let base = text(&base, generator.ends_in_newline());
        let style = case % 3;
        let working = merge(&base, &ours, &theirs, |options| {
            options.style_diff3(style == 1).style_zdiff3(style == 2);
        });
        let favoring = |favor| {
            merge(&base, &ours, &theirs, |options| {
                options.favor(favor);
            })
        };

        let regions = regions(
            Sides {
                ours: &ours,
                theirs: &theirs,
            },
            &working,
            MARKER_SIZE,
        )
        .unwrap();

        let found = (
            pane(&regions, Side::Ours),
            pane(&regions, Side::Theirs),
            taking(&regions, Side::Ours),
            taking(&regions, Side::Theirs),
        );
        let wanted = (
            ours.clone(),
            theirs.clone(),
            favoring(git2::FileFavor::Ours),
            favoring(git2::FileFavor::Theirs),
        );
        assert_eq!(
            found, wanted,
            "case {case}: base {base:?} ours {ours:?} theirs {theirs:?} working {working:?}"
        );
    }
}

#[test]
fn a_file_git_merged_cleanly_reads_as_the_file_git_wrote_beside_both_sides() {
    let ours = "d\ndx0\ne\nb\na\na\nc\nb\nb\na\n";
    let theirs = "d\ne\nb\ndy\na\n}\nc\nb\na\na\n";
    let working = "d\ndx0\ne\nb\ndy\na\nc\nb\na\n";

    let regions = regions(Sides { ours, theirs }, working, MARKER_SIZE).unwrap();

    assert_eq!(
        (
            merged_output(&regions),
            pane(&regions, Side::Ours),
            pane(&regions, Side::Theirs),
        ),
        (working.to_owned(), ours.to_owned(), theirs.to_owned())
    );
}

#[test]
fn a_conflict_holds_each_sides_lines() {
    let ours = "top\nmine\nbottom\n";
    let theirs = "top\nyours\nbottom\n";
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(Sides { ours, theirs }, working, MARKER_SIZE).unwrap();

    assert_eq!(
        regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("top"),
                theirs_lines: lines("top"),
                merged_lines: lines("top"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("mine"),
                theirs_lines: lines("yours"),
            },
            MergeRegion::Merged {
                ours_lines: lines("bottom\n"),
                theirs_lines: lines("bottom\n"),
                merged_lines: lines("bottom\n"),
            },
        ]
    );
}

fn conflicts(regions: &[MergeRegion]) -> Vec<(Vec<String>, Vec<String>)> {
    regions
        .iter()
        .filter_map(|region| match region {
            MergeRegion::Conflict {
                ours_lines,
                theirs_lines,
            } => Some((ours_lines.clone(), theirs_lines.clone())),
            MergeRegion::Merged { .. } => None,
        })
        .collect()
}

#[test]
fn an_inserted_block_and_a_replaced_blank_line_have_different_ancestors() {
    for (marked, expected) in [("", vec![]), ("\n", vec![""])] {
        let working = format!(
            "top\n<<<<<<< HEAD\nmine\n||||||| base\n{marked}=======\nyours\n>>>>>>> topic\nbottom"
        );
        let ancestor = format!("top\n{marked}bottom");
        let excerpt = super::marked_ancestor(
            &working,
            MARKER_SIZE,
            0,
            &lines("mine"),
            &lines("yours"),
            &ancestor,
        );
        assert_eq!(excerpt, Some(expected));
    }
}

#[test]
fn the_base_of_a_diff3_conflict_belongs_to_neither_side() {
    let working =
        "top\n<<<<<<< HEAD\nmine\n||||||| base\nold\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_line_the_user_removed_after_a_conflict_stays_in_the_side_that_has_it() {
    let ours = "top\nmine\nkept\nbottom\n";
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours,
            theirs: "top\nyours\nkept\nbottom\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(pane(&regions, Side::Ours), ours);
}

#[test]
fn a_conflict_that_never_closes_is_refused() {
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\nbottom\n";

    let read = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        MARKER_SIZE,
    );

    assert!(matches!(read, Err(ReadError::UnclosedConflict)));
}

#[test]
fn markers_of_the_default_size_are_read_when_the_attributes_name_another() {
    let working = "top\n<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\nbottom\n";

    let regions = regions(
        Sides {
            ours: "top\nmine\nbottom\n",
            theirs: "top\nyours\nbottom\n",
        },
        working,
        3,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_file_git_did_not_merge_is_one_conflict_between_the_sides() {
    let ours = "top\nmine\nmore\nbottom\n";
    let theirs = "top\nyours\nbottom\n";

    let regions = unmerged_regions(Sides { ours, theirs }).unwrap();

    assert_eq!(
        regions,
        [
            MergeRegion::Merged {
                ours_lines: lines("top"),
                theirs_lines: lines("top"),
                merged_lines: lines("top"),
            },
            MergeRegion::Conflict {
                ours_lines: lines("mine\nmore"),
                theirs_lines: lines("yours"),
            },
            MergeRegion::Merged {
                ours_lines: lines("bottom\n"),
                theirs_lines: lines("bottom\n"),
                merged_lines: lines("bottom\n"),
            },
        ]
    );
}

#[test]
fn a_conflict_that_ends_a_file_without_a_newline_resolves_without_one() {
    let working = "<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\n";

    let regions = regions(
        Sides {
            ours: "mine",
            theirs: "yours",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(
        (taking(&regions, Side::Ours), taking(&regions, Side::Theirs)),
        ("mine".to_owned(), "yours".to_owned())
    );
}

/// Inside the conflict, the newline both sides end on would be taken once per
/// side, so taking both sides would leave a blank line between them.
#[test]
fn a_newline_both_sides_end_on_stays_out_of_the_last_conflict() {
    let working = "<<<<<<< HEAD\nmine\n=======\nyours\n>>>>>>> feature\n";

    let regions = regions(
        Sides {
            ours: "mine\n",
            theirs: "yours\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine"), lines("yours"))]);
}

#[test]
fn a_conflict_reads_through_windows_line_endings() {
    let working =
        "top\r\n<<<<<<< HEAD\r\nmine\r\n=======\r\nyours\r\n>>>>>>> feature\r\nbottom\r\n";

    let regions = regions(
        Sides {
            ours: "top\r\nmine\r\nbottom\r\n",
            theirs: "top\r\nyours\r\nbottom\r\n",
        },
        working,
        MARKER_SIZE,
    )
    .unwrap();

    assert_eq!(conflicts(&regions), [(lines("mine\r"), lines("yours\r"))]);
}

mod when_a_line_looks_like_a_marker {
    use super::{MARKER_SIZE, Sides, conflicts, lines, regions};

    #[test]
    fn a_marker_run_followed_by_more_text_is_content() {
        let working =
            "top\n<<<<<<< HEAD\nmine\n=======x\n=======\nyours\n>>>>>>> feature\nbottom\n";

        let regions = regions(
            Sides {
                ours: "top\nmine\n=======x\nbottom\n",
                theirs: "top\nyours\nbottom\n",
            },
            working,
            MARKER_SIZE,
        )
        .unwrap();

        assert_eq!(
            conflicts(&regions),
            [(lines("mine\n=======x"), lines("yours"))]
        );
    }

    #[test]
    fn a_run_of_another_size_is_content() {
        let working =
            "top\n<<<<<<<<< HEAD\nmine\n=======\n=========\nyours\n>>>>>>>>> feature\nbottom\n";

        let regions = regions(
            Sides {
                ours: "top\nmine\n=======\nbottom\n",
                theirs: "top\nyours\nbottom\n",
            },
            working,
            9,
        )
        .unwrap();

        assert_eq!(
            conflicts(&regions),
            [(lines("mine\n======="), lines("yours"))]
        );
    }
}
