use trunk_lib::word_spans::LinePairing;

use crate::common::context::TestContext;

#[test]
fn ambiguous_slider_lands_on_the_boundary_git_cli_picks() {
    // Duplicating the "a\n\nb" stanza lets the inserted run slide: Myers
    // alone emits +a +blank +b after the context "b" (old_start 3); git CLI's
    // default indent heuristic emits +b +a +blank before it (old_start 2).
    // Verified against `git diff --indent-heuristic` / `--no-indent-heuristic`.
    let ctx = TestContext::builder()
        .with_file("slider.txt", "1\n2\na\n\nb\n3\n4\n")
        .with_commit("Initial commit")
        .build();

    std::fs::write(
        ctx.repo_path().join("slider.txt"),
        "1\n2\na\n\nb\na\n\nb\n3\n4\n",
    )
    .unwrap();

    let file_diffs = ctx
        .diff_unstaged("slider.txt")
        .expect("diff_unstaged failed");
    let added: Vec<&str> = file_diffs[0]
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Add))
        .map(|l| l.content.trim_end_matches('\n'))
        .collect();

    assert_eq!(
        added,
        vec!["b", "a", ""],
        "expected the indent-heuristic placement git CLI chooses"
    );
}

#[test]
fn reflowed_paragraph_lines_carry_their_partner() {
    let old = "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n  wins over this skill. A language file wins over this core file. The doctrine holds\n  the reasons at principle level and wins where this skill seems to differ from it.\n";
    let new = "- On conflict, the more specific rule governs. A language file wins over this core\n  file. The doctrine holds the reasons at principle level and wins where this skill\n  seems to differ from it.\n";
    let ctx = TestContext::builder()
        .with_file("core.md", old)
        .with_commit("Initial commit")
        .build();

    std::fs::write(ctx.repo_path().join("core.md"), new).unwrap();

    let file_diffs = ctx.diff_unstaged("core.md").expect("diff failed");
    let pairings: Vec<_> = file_diffs[0].hunks[0]
        .lines
        .iter()
        .filter(|l| !matches!(l.origin, trunk_lib::file_diff::DiffOrigin::Context))
        .map(|l| l.pairing)
        .collect();

    assert_eq!(
        pairings,
        vec![
            LinePairing::Partner { line: 3 },
            LinePairing::Partner { line: 4 },
            LinePairing::Partner { line: 5 },
            LinePairing::Partner { line: 0 },
            LinePairing::Partner { line: 1 },
            LinePairing::Partner { line: 2 },
        ],
        "each reflowed line names its homologous counterpart"
    );
}
