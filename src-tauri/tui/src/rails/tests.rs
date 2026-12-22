use super::{Cell, Glyphs, Link, Marker, Node, Shape, rasterize};
use super::{DOWN_LEFT, DOWN_RIGHT, LEFT_RIGHT, UP_DOWN, UP_LEFT, UP_RIGHT};

fn commit(column: usize, parents: &[usize]) -> Node {
    Node {
        column,
        color: column,
        marker: Marker::Commit,
        links: parents
            .iter()
            .map(|&parent_row| Link {
                parent_row,
                color: column,
                dashed: false,
            })
            .collect(),
    }
}

fn picture(rows: &[Vec<Cell>]) -> Vec<String> {
    drawn(rows, Glyphs::Box)
}

fn drawn(rows: &[Vec<Cell>], glyphs: Glyphs) -> Vec<String> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.glyph(glyphs))
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

#[test]
fn a_parent_link_in_the_same_lane_fills_the_rows_between() {
    let nodes = [commit(0, &[2]), commit(1, &[]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(picture(&rows), ["●", "│ ●", "●"]);
}

#[test]
fn a_merge_crosses_its_own_row_and_a_fork_joins_on_its_parents_row() {
    let merge = Node {
        marker: Marker::Merge,
        ..commit(0, &[1, 2])
    };
    let nodes = [merge, commit(0, &[3]), commit(1, &[3]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(picture(&rows), ["○─╮", "● │", "│ ●", "●─╯"]);
}

#[test]
fn a_fork_to_the_right_turns_the_other_way() {
    let nodes = [commit(0, &[2]), commit(0, &[]), commit(1, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(picture(&rows), ["●", "●", "╰─●"]);
}

#[test]
fn a_merge_crossing_another_lane_joins_it() {
    let merge = Node {
        marker: Marker::Merge,
        ..commit(0, &[2, 4])
    };
    let nodes = [
        commit(1, &[3]),
        merge,
        commit(0, &[]),
        commit(1, &[]),
        commit(2, &[]),
    ];

    let rows = rasterize(&nodes);

    assert_eq!(picture(&rows), ["  ●", "○─┼─╮", "● │ │", "  ● │", "    ●"]);
}

#[test]
fn a_stash_link_is_dashed() {
    let stash = Node {
        marker: Marker::Stash,
        links: vec![Link {
            parent_row: 2,
            color: 1,
            dashed: true,
        }],
        ..commit(1, &[])
    };
    let nodes = [stash, commit(0, &[2]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(picture(&rows), ["  ⬚", "● ┊", "●┄╯"]);
}

// The branch drawing glyphs, U+F5D0 to U+F60D, as kitty's `decorations.c` and
// Ghostty's `sprite/draw/branch.zig` draw them. A node reaches the cell edges its lines
// leave by, so nodes in adjacent rows join.
const FILLED_DOWN: &str = "\u{F5F6}";
const FILLED_UP: &str = "\u{F5F8}";
const FILLED_UP_DOWN: &str = "\u{F5FA}";
const FILLED_UP_RIGHT: &str = "\u{F600}";
const FILLED_LEFT: &str = "\u{F5F2}";
const HOLLOW_RIGHT_DOWN: &str = "\u{F5FD}";
/// A line straight down with a curve from the left edge into it below.
const DOWN_THROUGH_WITH_LEFT_TURNING_DOWN: &str = "\u{F5DE}";

#[test]
fn with_branch_glyphs_commits_in_one_lane_join_across_rows() {
    let nodes = [commit(0, &[1]), commit(0, &[2]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(
        drawn(&rows, Glyphs::Branch),
        [FILLED_DOWN, FILLED_UP_DOWN, FILLED_UP]
    );
}

#[test]
fn with_branch_glyphs_a_merge_is_hollow_and_reaches_its_lines() {
    let merge = Node {
        marker: Marker::Merge,
        ..commit(0, &[1, 2])
    };
    let nodes = [merge, commit(0, &[3]), commit(1, &[3]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(
        drawn(&rows, Glyphs::Branch),
        [
            format!("{HOLLOW_RIGHT_DOWN}─╮"),
            format!("{FILLED_UP_DOWN} │"),
            format!("│ {FILLED_UP_DOWN}"),
            format!("{FILLED_UP_RIGHT}─╯"),
        ]
    );
}

#[test]
fn with_branch_glyphs_a_curve_into_a_lane_that_runs_on_keeps_both() {
    let merge = Node {
        marker: Marker::Merge,
        ..commit(0, &[2, 3])
    };
    let nodes = [commit(1, &[3]), merge, commit(0, &[]), commit(1, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(
        drawn(&rows, Glyphs::Branch)[1],
        format!("{HOLLOW_RIGHT_DOWN}─{DOWN_THROUGH_WITH_LEFT_TURNING_DOWN}")
    );
}

#[test]
fn with_branch_glyphs_a_merge_crossing_another_lane_crosses_it() {
    let merge = Node {
        marker: Marker::Merge,
        ..commit(0, &[2, 4])
    };
    let nodes = [
        commit(1, &[3]),
        merge,
        commit(0, &[]),
        commit(1, &[]),
        commit(2, &[]),
    ];

    let rows = rasterize(&nodes);

    assert_eq!(
        drawn(&rows, Glyphs::Branch)[1],
        format!("{HOLLOW_RIGHT_DOWN}─┼─╮")
    );
}

#[test]
fn with_branch_glyphs_a_stash_keeps_its_own_marker_and_dashed_link() {
    let stash = Node {
        marker: Marker::Stash,
        links: vec![Link {
            parent_row: 2,
            color: 1,
            dashed: true,
        }],
        ..commit(1, &[])
    };
    let nodes = [stash, commit(0, &[2]), commit(0, &[])];

    let rows = rasterize(&nodes);

    assert_eq!(
        drawn(&rows, Glyphs::Branch),
        [
            "  ⬚".to_owned(),
            format!("{FILLED_DOWN} ┊"),
            format!("{FILLED_UP_RIGHT}┄╯"),
        ]
    );
}

#[test]
fn a_node_joined_from_the_left_reaches_its_left_edge() {
    let rows = rasterize(&[commit(0, &[])]);

    let joined = rows[0][0].joined_from_left();

    assert_eq!(joined.glyph(Glyphs::Branch).to_string(), FILLED_LEFT);
    assert_eq!(joined.glyph(Glyphs::Box), '●');
}

/// Kitty's `decorations.c` builds U+F5DA to U+F5ED from a line and rounded corners, in
/// this order. Its corners are named for where they sit in a box: `TOP_LEFT` is ╭.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn each_combined_glyph_joins_the_edges_kitty_draws_it_with() {
    let kitty = [
        ("vline BOTTOM_LEFT", UP_DOWN | UP_RIGHT),
        ("vline TOP_LEFT", UP_DOWN | DOWN_RIGHT),
        ("BOTTOM_LEFT TOP_LEFT", UP_RIGHT | DOWN_RIGHT),
        ("vline BOTTOM_RIGHT", UP_DOWN | UP_LEFT),
        ("vline TOP_RIGHT", UP_DOWN | DOWN_LEFT),
        ("TOP_RIGHT BOTTOM_RIGHT", DOWN_LEFT | UP_LEFT),
        ("hline TOP_RIGHT", LEFT_RIGHT | DOWN_LEFT),
        ("hline TOP_LEFT", LEFT_RIGHT | DOWN_RIGHT),
        ("TOP_LEFT TOP_RIGHT", DOWN_RIGHT | DOWN_LEFT),
        ("hline BOTTOM_RIGHT", LEFT_RIGHT | UP_LEFT),
        ("hline BOTTOM_LEFT", LEFT_RIGHT | UP_RIGHT),
        ("BOTTOM_LEFT BOTTOM_RIGHT", UP_RIGHT | UP_LEFT),
        (
            "vline BOTTOM_LEFT BOTTOM_RIGHT",
            UP_DOWN | UP_RIGHT | UP_LEFT,
        ),
        ("vline TOP_LEFT TOP_RIGHT", UP_DOWN | DOWN_RIGHT | DOWN_LEFT),
        (
            "hline TOP_RIGHT BOTTOM_RIGHT",
            LEFT_RIGHT | DOWN_LEFT | UP_LEFT,
        ),
        (
            "hline BOTTOM_LEFT TOP_LEFT",
            LEFT_RIGHT | UP_RIGHT | DOWN_RIGHT,
        ),
        (
            "vline TOP_LEFT BOTTOM_RIGHT",
            UP_DOWN | DOWN_RIGHT | UP_LEFT,
        ),
        (
            "vline TOP_RIGHT BOTTOM_LEFT",
            UP_DOWN | DOWN_LEFT | UP_RIGHT,
        ),
        (
            "hline TOP_LEFT BOTTOM_RIGHT",
            LEFT_RIGHT | DOWN_RIGHT | UP_LEFT,
        ),
        (
            "hline TOP_RIGHT BOTTOM_LEFT",
            LEFT_RIGHT | DOWN_LEFT | UP_RIGHT,
        ),
    ];

    for (offset, (drawn_with, pairs)) in (0..).zip(kitty) {
        let cell = Cell {
            shape: Shape::Lines {
                pairs,
                ends: 0,
                solid: true,
            },
            color: 0,
        };

        assert_eq!(
            cell.glyph(Glyphs::Branch),
            char::from_u32(0xF5DA + offset).unwrap(),
            "{drawn_with}"
        );
    }
}

/// Kitty and Ghostty order the dots by the edges their lines reach, filled then hollow.
#[test]
fn each_dot_reaches_the_edges_kitty_draws_it_with() {
    let kitty = [
        "", "R", "L", "LR", "D", "U", "UD", "RD", "LD", "RU", "LU", "UDR", "UDL", "LRD", "LRU",
        "UDLR",
    ];

    for (index, edges) in (0..).zip(kitty) {
        let mut rows = rasterize(&[commit(0, &[])]);
        let Shape::Node { edges: bits, .. } = &mut rows[0][0].shape else {
            unreachable!()
        };
        for (letter, bit) in [('U', 1), ('D', 2), ('L', 4), ('R', 8)] {
            if edges.contains(letter) {
                *bits |= bit;
            }
        }
        let commit = rows[0][0];
        let merge = Cell {
            shape: match commit.shape {
                Shape::Node { edges, .. } => Shape::Node {
                    marker: Marker::Merge,
                    edges,
                },
                other => other,
            },
            ..commit
        };

        let filled = char::from_u32(0xF5EE + 2 * index).unwrap();
        let hollow = char::from_u32(0xF5EF + 2 * index).unwrap();
        assert_eq!(commit.glyph(Glyphs::Branch), filled, "{edges}");
        assert_eq!(merge.glyph(Glyphs::Branch), hollow, "{edges}");
    }
}
