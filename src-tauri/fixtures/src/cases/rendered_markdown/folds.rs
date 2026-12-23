//! Edits to long documents, which the rendered view folds.

use super::Defect;

pub(super) fn unbolded_step() -> Defect {
    let steps = |text: &str| format!("# Steps\n\n{}", long_list(9, text, ""));

    Defect {
        file: "STEPS.md",
        before: steps("with **emphasis** here"),
        added: r"docs: add a twenty-step list",
        after: steps("with emphasis here"),
        edited: r"docs: unbold one step of twenty

Rendered view: the list folds, and step 9 survives the fold carrying its
tint. A fold that hides the one changed item shows the reader an unmarked
list in the default view, which is the defect.",
    }
}

pub(super) fn quoted_list() -> Defect {
    let quoted = |text: &str| format!("# Quoted\n\n{}", long_list(9, text, "> "));

    Defect {
        file: "QUOTED.md",
        before: quoted("as originally written"),
        added: r"docs: add a twenty-item list inside a blockquote",
        after: quoted("as revised today"),
        edited: r"docs: edit one item of a quoted list

Rendered view: the quoted list FOLDS, like the same list unquoted, and the
changed item's words are marked. Twenty quoted items rendered whole is the
defect (TRUNK-103) — a reader should not scan them all to find one edit.",
    }
}

pub(super) fn paragraph_far_from_the_edit() -> Defect {
    let page = |text: &str| {
        let list = long_list(9, text, "");

        format!(
            "# Row fold\n\nA paragraph far from the change, kept unchanged across both revisions.\n\n{list}"
        )
    };

    Defect {
        file: "ROWFOLD.md",
        before: page("before the row-level fix"),
        added: r"docs: add a paragraph far from a twenty-item list",
        after: page("after the row-level fix"),
        edited: r"docs: edit a list item far from an unrelated paragraph

Rendered view: hunk mode hides the paragraph, the same as source mode. Both
measure distance to the changed LINE, not to the whole changed block's span
(TRUNK-144, doc-60 finding F3). The paragraph on screen in hunk mode is the
defect — it sits more than three source lines from the one changed line, so
neither mode should show it.",
    }
}

pub(super) fn heading_far_from_the_edit() -> Defect {
    let page = |text: &str| {
        let filler = (0..8)
            .map(|i| format!("Filler sentence {i}, not part of the list below."))
            .collect::<Vec<_>>()
            .join("\n\n");

        format!("# Severity\n\n{filler}\n\n{}", long_list(5, text, ""))
    };

    Defect {
        file: "HEADING.md",
        before: page("before"),
        added: r"docs: add a heading, filler prose, then a twenty-item list",
        after: page("after"),
        edited: r"docs: edit one item of a list far below a heading

Rendered view: the heading '# Severity' stays on screen as context even though
it sits far outside the change's context window — the heading exception
(João, 2026-09-07, TRUNK-144 AC #9). Every filler sentence between the heading
and the list folds away: none of them is within three source lines of the
changed line, and only the heading itself is exempt from that rule.",
    }
}

pub(super) fn two_edits_far_apart() -> Defect {
    let page = |text: &str| format!("# Two gaps\n\n{}", two_far_changes(text));

    Defect {
        file: "TWOGAPS.md",
        before: page("before"),
        added: r"docs: add a thirty-item list",
        after: page("after"),
        edited: r"docs: edit two list items far enough apart to leave a gap between them

Rendered view: hunk mode shows THREE runs of visible items separated by TWO
fold notes — above the first change, between the two changes, and below the
second — because a surviving gap sits between the two context windows
(TRUNK-144 AC #4 doc-60 finding, the per-gap note).",
    }
}

pub(super) fn table() -> Defect {
    let table = |text: &str| {
        let rows = table_rows(10, text);

        format!("# Table fold\n\n| step | detail |\n| --- | --- |\n{rows}")
    };

    Defect {
        file: "TABLEFOLD.md",
        before: table("before"),
        added: r"docs: add a twenty-row table",
        after: table("after"),
        edited: r"docs: edit one row of a twenty-row table

Rendered view: the table folds like the lists above, and the hidden-rows note
spans both columns of its own row rather than sitting beside them — a table
row is a leaf like a list item, and its note must respect the table's shape.",
    }
}

/// Twenty steps, `prefix` before each, with `text` added to the one at `changed_at`.
fn long_list(changed_at: usize, text: &str, prefix: &str) -> String {
    let step = |i: usize| {
        if i == changed_at {
            return format!("{prefix}- step {i} {text}");
        }

        format!("{prefix}- step {i}")
    };

    (0..20).map(step).collect::<Vec<_>>().join("\n")
}

/// Thirty steps, two of them edited, with more steps between the two than their context
/// takes.
fn two_far_changes(text: &str) -> String {
    let step = |i: usize| match i {
        5 => format!("- step {i} {text} first"),
        24 => format!("- step {i} {text} second"),
        _ => format!("- step {i}"),
    };

    (0..30).map(step).collect::<Vec<_>>().join("\n")
}

/// The rows of a table, with `text` in the one at `changed_at`.
fn table_rows(changed_at: usize, text: &str) -> String {
    let row = |i: usize| {
        let detail = if i == changed_at { text } else { "v" };

        format!("| r{i} | {detail} |")
    };

    (0..20).map(row).collect::<Vec<_>>().join("\n")
}
