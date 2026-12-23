use super::*;
use std::time::Instant;

fn del(content: &str) -> DiffLine {
    DiffLine {
        origin: DiffOrigin::Delete,
        content: content.to_string(),
        old_lineno: Some(1),
        new_lineno: None,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

fn add(content: &str) -> DiffLine {
    DiffLine {
        origin: DiffOrigin::Add,
        content: content.to_string(),
        old_lineno: None,
        new_lineno: Some(1),
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

/// git's "\\ No newline at end of file" marker, which libgit2 hands back as a
/// line of the hunk between the delete and the add it annotates.
fn eofnl() -> DiffLine {
    DiffLine {
        origin: DiffOrigin::NoNewline,
        content: "\n\\ No newline at end of file\n".to_string(),
        old_lineno: None,
        new_lineno: None,
        spans: vec![],
        pairing: LinePairing::Unknown,
    }
}

fn emphasized(line: &DiffLine, spans: &[WordSpan]) -> Vec<String> {
    spans
        .iter()
        .filter(|s| s.emphasized)
        .map(|s| line.content[s.start as usize..s.end as usize].to_string())
        .collect()
}

fn all_emphasized(lines: &[DiffLine], spans: &[Vec<WordSpan>]) -> Vec<Vec<String>> {
    lines
        .iter()
        .zip(spans.iter())
        .map(|(l, s)| emphasized(l, s))
        .collect()
}

#[test]
fn emphasizes_only_the_changed_word() {
    let lines = vec![
        del("expect(cat.permissions.length).toBe(64);\n"),
        add("expect(cat.permissions.length).toBe(63);\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    assert_eq!(emphasized(&lines[0], &spans[0]), vec!["64"]);
    assert_eq!(emphasized(&lines[1], &spans[1]), vec!["63"]);
}

#[test]
fn a_carriage_return_inside_a_line_keeps_the_visible_word_offsets() {
    let lines = [
        del("first\rchange old value\n"),
        add("first\rchange new value\n"),
    ];
    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;
    assert_eq!(emphasized(&lines[0], &spans[0]), ["old"]);
    assert_eq!(emphasized(&lines[1], &spans[1]), ["new"]);
}

#[test]
fn emphasizes_changed_words_on_both_sides() {
    let lines = vec![del("const a = foo(1);\n"), add("const b = foo(2);\n")];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    assert_eq!(emphasized(&lines[0], &spans[0]), vec!["a", "1"]);
    assert_eq!(emphasized(&lines[1], &spans[1]), vec!["b", "2"]);
}

// The dotfiles baccec9 repro: deleting one sentence from a hard-wrapped
// paragraph reflows the two lines after it. Positional per-line pairing
// emphasized nearly every word of every line; run-level inline diff must
// emphasize exactly the removed sentence and leave the added side clean.
#[test]
fn reflowed_prose_emphasizes_only_the_removed_sentence() {
    let lines = vec![
        del(
            "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n",
        ),
        del(
            "  wins over this skill. A language file wins over this core file. The doctrine holds\n",
        ),
        del(
            "  the reasons at principle level and wins where this skill seems to differ from it.\n",
        ),
        add("- On conflict, the more specific rule governs. A language file wins over this core\n"),
        add(
            "  file. The doctrine holds the reasons at principle level and wins where this skill\n",
        ),
        add("  seems to differ from it.\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    for (i, line) in lines.iter().enumerate().skip(3) {
        assert_eq!(
            emphasized(line, &spans[i]),
            Vec::<String>::new(),
            "add side must carry no emphasis, line {i}"
        );
    }

    let removed: Vec<String> = spans[..3]
        .iter()
        .zip(lines.iter())
        .flat_map(|(s, l)| emphasized(l, s))
        .collect();
    let removed_words: Vec<&str> = removed.iter().flat_map(|t| t.split_whitespace()).collect();
    assert_eq!(
        removed_words.join(" "),
        "The repo's own AGENTS.md or CLAUDE.md wins over this skill.",
        "delete side must emphasize exactly the removed sentence"
    );
}

#[test]
fn whitespace_only_emphasis_does_not_survive() {
    let lines = vec![
        del(
            "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n",
        ),
        del(
            "  wins over this skill. A language file wins over this core file. The doctrine holds\n",
        ),
        del(
            "  the reasons at principle level and wins where this skill seems to differ from it.\n",
        ),
        add("- On conflict, the more specific rule governs. A language file wins over this core\n"),
        add(
            "  file. The doctrine holds the reasons at principle level and wins where this skill\n",
        ),
        add("  seems to differ from it.\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    for (line, line_spans) in lines.iter().zip(spans.iter()) {
        for text in emphasized(line, line_spans) {
            assert!(
                !text.trim().is_empty(),
                "whitespace-only emphasized span {text:?} on {:?}",
                line.content
            );
        }
    }
}

// The dotfiles a113532 repro: a bullet whose head and tail survive while
// the middle grows by two whole lines. A per-line coverage verdict marked
// the lightly-changed lines and left the fully-added middle unmarked, so
// the biggest change read as untouched. The edit-vs-rewrite verdict is one
// per run: a run that reads as an edit emphasizes all its changed regions.
#[test]
fn an_edited_run_emphasizes_its_fully_added_middle_lines() {
    let lines = vec![
        del("- **Carried**: our corpus already answers the need. Cite where, and say which side\n"),
        del("  answers it better; when the subject's side does, that difference is a gap\n"),
        del("  observed here, judged under Import.\n"),
        add("- **Carried**: our corpus already answers the need. Cite where, test the\n"),
        add("  citation against the worst case the mechanism guarded (a mechanism guarding\n"),
        add("  drift rather than a case is tested by comparison alone), and say which side\n"),
        add("  answers the need better. A citation that fails its case, and a need the\n"),
        add("  subject answers better, are both gaps observed here, judged under Import.\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    let added = [
        (4, "citation against the worst case the mechanism guarded"),
        (5, "drift rather than a case is tested by comparison alone"),
    ];
    for (i, text) in added {
        let marked = emphasized(&lines[i], &spans[i]).join("");
        assert!(
            marked.contains(text),
            "added middle line {i} must emphasize {text:?}, got {marked:?}"
        );
    }
}

#[test]
fn a_rewrite_dominated_run_drops_its_small_edits_too() {
    let lines = vec![
        del("let total = 1;\n"),
        del("The quick brown fox jumps over the lazy dog near the river bank.\n"),
        add("let total = 2;\n"),
        add("Metrics are flushed every thirty seconds unless the buffer fills.\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    assert_eq!(
        all_emphasized(&lines, &spans),
        vec![Vec::<String>::new(); 4],
        "a run that reads as a rewrite carries plain coloring throughout, not islands of marks"
    );
}

#[test]
fn dense_rewrite_gets_plain_coloring_without_emphasis() {
    let lines = vec![
        del("The quick brown fox jumps over the lazy dog near the river bank today.\n"),
        del("Server configuration lives in a YAML file loaded at startup by the daemon.\n"),
        add("Metrics are flushed every thirty seconds unless the buffer fills up first.\n"),
        add("Retry budgets cap exponential backoff so queues drain before clients give up.\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    assert_eq!(
        all_emphasized(&lines, &spans),
        vec![Vec::<String>::new(); 4],
        "dissimilar lines must show plain add/delete coloring, never scattered emphasis"
    );
}

fn pairings(lines: &[DiffLine], deadline: &WordDiffDeadline) -> Vec<LinePairing> {
    compute_word_spans_for_hunk(lines, deadline).pairing
}

#[test]
fn an_inserted_field_leaves_the_following_edits_aligned() {
    use LinePairing::{Alone, Partner};
    let lines = [
        del("const name = user.name;\n"),
        del("const email = user.email;\n"),
        add("const id = user.id;\n"),
        add("const name = user.fullName;\n"),
        add("const email = user.primaryEmail;\n"),
    ];

    let pairs = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        pairs,
        [
            Partner { line: 3 },
            Partner { line: 4 },
            Alone,
            Partner { line: 0 },
            Partner { line: 1 },
        ]
    );
}

#[test]
fn a_new_field_gets_a_plain_line_and_renamed_members_keep_their_receiver() {
    let lines = [
        del("const name = user.name;\n"),
        del("const email = user.email;\n"),
        add("const id = user.id;\n"),
        add("const name = user.fullName;\n"),
        add("const email = user.primaryEmail;\n"),
    ];

    let diff = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [
            vec!["name"],
            vec!["email"],
            vec![],
            vec!["fullName"],
            vec!["primaryEmail"]
        ]
    );
}

#[test]
fn a_longer_member_rename_stays_aligned_before_a_short_insertion() {
    use LinePairing::{Alone, Partner};
    let lines = [
        del("const email = user.email;\n"),
        add("const email = user.primaryNotificationEmail;\n"),
        add("const id = user.id;\n"),
    ];

    let pairs = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(pairs, [Partner { line: 1 }, Partner { line: 0 }, Alone]);
}

#[test]
fn a_longer_member_rename_stays_aligned_after_a_short_insertion() {
    use LinePairing::{Alone, Partner};
    let lines = [
        del("const email = user.email;\n"),
        add("const id = user.id;\n"),
        add("const email = user.primaryNotificationEmail;\n"),
    ];

    let pairs = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(pairs, [Partner { line: 2 }, Alone, Partner { line: 0 }]);
}

#[test]
fn a_removed_field_stays_alone_even_if_the_next_field_grows_longer() {
    use LinePairing::{Alone, Partner};
    let lines = [
        del("const name = user.name;\n"),
        del("const id = user.id;\n"),
        del("const email = user.email;\n"),
        add("const name = user.fullName;\n"),
        add("const email = user.primaryNotificationEmail;\n"),
    ];

    let pairs = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        pairs,
        [
            Partner { line: 3 },
            Alone,
            Partner { line: 4 },
            Partner { line: 0 },
            Partner { line: 2 },
        ]
    );
}

#[test]
fn an_operator_change_remains_visible_after_reindentation() {
    let lines = [
        del("  return value < limit;\n"),
        add("    return value > limit;\n"),
    ];

    let diff = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(all_emphasized(&lines, &diff.spans), [vec!["<"], vec![">"]]);
}

#[test]
fn a_member_rename_at_eof_keeps_the_receiver_quiet_without_a_final_newline() {
    let lines = [del("user.name"), eofnl(), add("user.fullName"), eofnl()];

    let diff = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [vec!["name"], vec![], vec!["fullName"], vec![]]
    );
}

#[test]
fn a_changed_member_keeps_its_common_path_on_both_sides() {
    let lines = [del("user.home.city\n"), add("user.work.city\n")];

    let diff = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        all_emphasized(&lines, &diff.spans),
        [vec!["home"], vec!["work"]]
    );
}

#[test]
fn reflowed_prose_pairs_each_line_with_its_reflowed_counterpart() {
    let lines = vec![
        del(
            "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n",
        ),
        del(
            "  wins over this skill. A language file wins over this core file. The doctrine holds\n",
        ),
        del(
            "  the reasons at principle level and wins where this skill seems to differ from it.\n",
        ),
        add("- On conflict, the more specific rule governs. A language file wins over this core\n"),
        add(
            "  file. The doctrine holds the reasons at principle level and wins where this skill\n",
        ),
        add("  seems to differ from it.\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![
            LinePairing::Partner { line: 3 },
            LinePairing::Partner { line: 4 },
            LinePairing::Partner { line: 5 },
            LinePairing::Partner { line: 0 },
            LinePairing::Partner { line: 1 },
            LinePairing::Partner { line: 2 },
        ]
    );
}

#[test]
fn a_no_newline_marker_does_not_split_the_run_it_sits_in() {
    let lines = vec![
        del("the final line of the file\n"),
        eofnl(),
        add("the final line of the file\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![
            LinePairing::Partner { line: 2 },
            LinePairing::Unknown,
            LinePairing::Partner { line: 0 },
        ],
        "the marker annotates the delete; it must not end the delete run and strand the add"
    );
}

#[test]
fn a_marker_on_each_side_still_leaves_one_replacement() {
    let lines = vec![
        del("the quick brown fox jumps over the lazy dog"),
        eofnl(),
        add("the quick brown cat jumps over the lazy dog"),
        eofnl(),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![
            LinePairing::Partner { line: 2 },
            LinePairing::Unknown,
            LinePairing::Partner { line: 0 },
            LinePairing::Unknown,
        ],
        "a file lacking its final newline on both sides carries two markers, and \
             neither is a line to seat"
    );
}

#[test]
fn dense_rewrite_lines_stay_alone() {
    let lines = vec![
        del("The quick brown fox jumps over the lazy dog near the river bank today.\n"),
        del("Server configuration lives in a YAML file loaded at startup by the daemon.\n"),
        add("Metrics are flushed every thirty seconds unless the buffer fills up first.\n"),
        add("Retry budgets cap exponential backoff so queues drain before clients give up.\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![LinePairing::Alone; 4]
    );
}

// The op's own refinement produced emphasis and "let total" passes the
// word-share check, but the rewrite verdict cleared the op: a cleared op
// stops vouching for positional pairing entirely.
#[test]
fn a_rewrite_dominated_run_does_not_vouch_for_its_similar_pair() {
    let lines = vec![
        del("let total = 1;\n"),
        del("The quick brown fox jumps over the lazy dog near the river bank.\n"),
        add("let total = 2;\n"),
        add("Metrics are flushed every thirty seconds unless the buffer fills.\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![LinePairing::Alone; 4]
    );
}

#[test]
fn an_unrelated_line_inside_an_accepted_replace_stays_alone() {
    let lines = vec![
        del("let total = sum(values);\n"),
        del("zebra quantum harpsichord velvet\n"),
        add("let total = sum(values) + 1;\n"),
        add("mitochondria asphalt trombone glacier\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![
            LinePairing::Partner { line: 2 },
            LinePairing::Alone,
            LinePairing::Partner { line: 0 },
            LinePairing::Alone,
        ],
        "a pair sharing no words is never seated side by side"
    );
}

#[test]
fn a_line_whose_twin_sits_elsewhere_does_not_pair_with_a_stranger() {
    let lines = vec![
        del("aaa bbb ccc\n"),
        add("xxx yyy zzz\n"),
        add("aaa bbb ccc extra\n"),
    ];

    let pairing = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_ne!(
        pairing[0],
        LinePairing::Partner { line: 1 },
        "the delete shares no words with the first add and must not be seated beside it"
    );
}

#[test]
fn an_inserted_line_does_not_displace_the_edited_line_it_precedes() {
    let lines = vec![
        del("const shortcut = 'Ctrl+O';\n"),
        add("// local edit\n"),
        add("const shortcut = 'Ctrl+K';\n"),
    ];

    let pairing = pairings(&lines, &WordDiffDeadline::for_a_file());

    assert_eq!(
        pairing,
        [
            LinePairing::Partner { line: 2 },
            LinePairing::Alone,
            LinePairing::Partner { line: 0 }
        ]
    );
}

#[test]
fn a_one_sided_run_is_alone() {
    let lines = vec![del("gone\n"), del("also gone\n")];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![LinePairing::Alone; 2]
    );
}

#[test]
fn a_guarded_run_leaves_pairing_unknown() {
    let long = "x".repeat(600) + "\n";
    let lines = vec![del(&long), add(&long.replace('x', "y"))];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![LinePairing::Unknown; 2]
    );
}

#[test]
fn leftover_lines_of_an_uneven_replace_stay_alone() {
    let lines = vec![
        del("let total = sum(values);\n"),
        del("return total;\n"),
        add("let total = sum(values) + 1;\n"),
    ];

    assert_eq!(
        pairings(&lines, &WordDiffDeadline::for_a_file()),
        vec![
            LinePairing::Partner { line: 2 },
            LinePairing::Alone,
            LinePairing::Partner { line: 0 },
        ]
    );
}

#[test]
fn a_spent_budget_yields_plain_coloring_instead_of_late_emphasis() {
    let lines = vec![
        del("expect(cat.permissions.length).toBe(64);\n"),
        add("expect(cat.permissions.length).toBe(63);\n"),
    ];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::at(Instant::now())).spans;

    assert_eq!(
        all_emphasized(&lines, &spans),
        vec![Vec::<String>::new(); 2],
        "a file whose refinement budget is spent gets no further emphasis"
    );
}

#[test]
fn unpaired_runs_get_no_emphasis() {
    let lines = vec![del("gone\n"), del("also gone\n")];

    let spans = compute_word_spans_for_hunk(&lines, &WordDiffDeadline::for_a_file()).spans;

    assert_eq!(
        all_emphasized(&lines, &spans),
        vec![Vec::<String>::new(); 2]
    );
}
