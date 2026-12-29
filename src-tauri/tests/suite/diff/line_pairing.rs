use trunk_git::diff::Origin;
use trunk_lib::word_spans::LinePairing;

use crate::diff::fixtures::drawn::drawn_changes;
use crate::diff::fixtures::edits::{lines_of_edit, uncommitted_edit};

#[test]
fn ambiguous_slider_lands_on_the_boundary_git_cli_picks() {
    // Duplicating the "a\n\nb" stanza lets the inserted run slide: Myers
    // alone emits +a +blank +b after the context "b" (old_start 3); git CLI's
    // default indent heuristic emits +b +a +blank before it (old_start 2).
    // Verified against `git diff --indent-heuristic` / `--no-indent-heuristic`.
    let context = uncommitted_edit(
        "slider.txt",
        "1\n2\na\n\nb\n3\n4\n",
        "1\n2\na\n\nb\na\n\nb\n3\n4\n",
    );

    let file = context.diff_unstaged("slider.txt").unwrap();

    assert_eq!(drawn_changes(&file), "+b\n+a\n+\n");
}

#[test]
fn reflowed_paragraph_lines_carry_their_partner() {
    let old = "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n  wins over this skill. A language file wins over this core file. The doctrine holds\n  the reasons at principle level and wins where this skill seems to differ from it.\n";
    let new = "- On conflict, the more specific rule governs. A language file wins over this core\n  file. The doctrine holds the reasons at principle level and wins where this skill\n  seems to differ from it.\n";

    let lines = lines_of_edit("core.md", old, new);

    let pairings: Vec<_> = lines
        .iter()
        .filter(|line| line.origin != Origin::Context)
        .map(|line| line.pairing)
        .collect();
    assert_eq!(
        pairings,
        [
            LinePairing::Partner { line: 3 },
            LinePairing::Partner { line: 4 },
            LinePairing::Partner { line: 5 },
            LinePairing::Partner { line: 0 },
            LinePairing::Partner { line: 1 },
            LinePairing::Partner { line: 2 },
        ]
    );
}
