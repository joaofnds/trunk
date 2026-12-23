use super::*;
use crate::file_diff::{DiffStatus, LinePairing};

const LET_LINE: &str = "let total = 1;";

/// A string that never closes, whose quote says nothing about whether it opens one or ends
/// one. Only a parse that reads this line colours the lines below it as a string.
const OPEN_STRING: &str = "let text = \"an unterminated string";

/// `count` lines of plain Rust, with `overrides` replacing the 1-based lines
/// they name. A window test proves nothing unless its side content really
/// reaches the line the test names.
fn rust_side(count: u32, overrides: &[(u32, &str)]) -> Vec<u8> {
    let mut lines: Vec<String> = (1..=count).map(|_| LET_LINE.to_string()).collect();

    for (lineno, content) in overrides {
        lines[(*lineno - 1) as usize] = (*content).to_string();
    }

    lines.join("\n").into_bytes()
}

/// One hunk holding one line, numbered on the side its origin reads from.
fn one_line_hunk(origin: DiffOrigin, lineno: u32, content: &str) -> DiffHunk {
    let (old_lineno, new_lineno) = match origin {
        DiffOrigin::Delete => (Some(lineno), None),
        _ => (None, Some(lineno)),
    };

    DiffHunk {
        header: format!("@@ -{lineno},1 +{lineno},1 @@"),
        old_start: lineno,
        old_lines: 1,
        new_start: lineno,
        new_lines: 1,
        fingerprint: None,
        lines: vec![DiffLine {
            origin,
            content: format!("{content}\n"),
            old_lineno,
            new_lineno,
            spans: vec![],
            pairing: LinePairing::Unknown,
        }],
    }
}

fn rust_file_diff(hunks: Vec<DiffHunk>) -> FileDiff {
    FileDiff {
        path: "window.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks,
    }
}

fn syntax_classes(line: &DiffLine) -> Vec<&str> {
    line.spans
        .iter()
        .map(|s| s.syntax_class.as_str())
        .filter(|c| !c.is_empty())
        .collect()
}

// A changed markdown line mixing **bold** and `code` is exactly the shape
// that made syntect's Markdown grammar backtrack. Enrichment must now leave
// the syntax class empty (grammar never built) while keeping the word-diff
// emphasis that makes the change legible.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn enrich_drops_markdown_syntax_but_keeps_word_emphasis() {
    let old_content = "the value is plain here\n";
    let new_content = "the value is **bold** `code` here\n";
    let mut file_diffs = vec![FileDiff {
        path: "notes.md".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -1 +1 @@".to_string(),
            old_start: 1,
            old_lines: 1,
            new_start: 1,
            new_lines: 1,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Delete,
                    content: old_content.to_string(),
                    old_lineno: Some(1),
                    new_lineno: None,
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: new_content.to_string(),
                    old_lineno: None,
                    new_lineno: Some(1),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    // Real, matching side content: proves the empty syntax_class comes from
    // the Markdown grammar refusal, not from missing/unavailable content.
    let sides = vec![SideContent {
        old: Some(old_content.as_bytes().to_vec()),
        new: Some(new_content.as_bytes().to_vec()),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let added = &file_diffs[0].hunks[0].lines[1];
    assert!(
        added.spans.iter().all(|s| s.syntax_class.is_empty()),
        "markdown line must carry no syntax_class spans"
    );
    assert!(
        added.spans.iter().any(|s| s.emphasized),
        "word-diff emphasis must survive the dropped highlighting"
    );
}

/// The exact read the Svelte views perform: `content.slice(start, end)`
/// indexes UTF-16 code units, so asserting through it proves the shipped
/// offsets land on the characters the user sees emphasized.
fn utf16_slice(content: &str, start: u32, end: u32) -> String {
    let units: Vec<u16> = content.encode_utf16().collect();
    String::from_utf16_lossy(&units[start as usize..end as usize])
}

fn emphasized_utf16(line: &DiffLine) -> Vec<String> {
    line.spans
        .iter()
        .filter(|s| s.emphasized)
        .map(|s| utf16_slice(&line.content, s.start, s.end))
        .collect()
}

fn one_word_edit_diff(
    path: &str,
    old_line: &str,
    new_line: &str,
) -> (Vec<FileDiff>, Vec<SideContent>) {
    let old_content = format!("{old_line}\n");
    let new_content = format!("{new_line}\n");
    let file_diffs = vec![FileDiff {
        path: path.to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -1 +1 @@".to_string(),
            old_start: 1,
            old_lines: 1,
            new_start: 1,
            new_lines: 1,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Delete,
                    content: old_content.clone(),
                    old_lineno: Some(1),
                    new_lineno: None,
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: new_content.clone(),
                    old_lineno: None,
                    new_lineno: Some(1),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    let sides = vec![SideContent {
        old: Some(old_content.into_bytes()),
        new: Some(new_content.into_bytes()),
    }];
    (file_diffs, sides)
}

#[test]
fn emphasis_lands_on_the_changed_word_after_accented_characters() {
    let (mut file_diffs, sides) =
        one_word_edit_diff("notes.txt", "ação já começou aqui", "ação já terminou aqui");

    enrich_file_diffs(&mut file_diffs, &sides);

    let lines = &file_diffs[0].hunks[0].lines;
    assert_eq!(emphasized_utf16(&lines[0]), vec!["começou"]);
    assert_eq!(emphasized_utf16(&lines[1]), vec!["terminou"]);
}

// An emoji is one code point but two UTF-16 units (a surrogate pair), so a
// char-count conversion would still shift; only a code-unit count lands.
#[test]
fn emphasis_lands_on_the_changed_word_after_an_emoji() {
    let (mut file_diffs, sides) =
        one_word_edit_diff("notes.txt", "🎉 muda velho agora", "🎉 muda novo agora");

    enrich_file_diffs(&mut file_diffs, &sides);

    let lines = &file_diffs[0].hunks[0].lines;
    assert_eq!(emphasized_utf16(&lines[0]), vec!["velho"]);
    assert_eq!(emphasized_utf16(&lines[1]), vec!["novo"]);
}

#[test]
fn syntax_spans_land_on_their_tokens_after_accented_characters() {
    let (mut file_diffs, sides) = one_word_edit_diff(
        "example.rs",
        "let saudação = 1; // nota",
        "let saudação = 2; // nota",
    );

    enrich_file_diffs(&mut file_diffs, &sides);

    let add_line = &file_diffs[0].hunks[0].lines[1];
    let comment_texts: Vec<String> = add_line
        .spans
        .iter()
        .filter(|s| s.syntax_class == "syn-comment")
        .map(|s| utf16_slice(&add_line.content, s.start, s.end))
        .collect();
    assert_eq!(comment_texts.concat(), "// nota");
}

// Reproduces the diagnosed defect (F1): a hunk starting mid multi-line string.
// A fresh per-hunk highlighter parses "FROM t\";" from a default top-level
// state and misreads it; seeded with the real preceding file content, the
// parser is inside the string where it should be, and resumes as code once
// the string actually closes.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn enrich_highlights_a_hunk_that_starts_mid_string_from_real_side_content() {
    let new_content = concat!(
        "fn build_sql() -> String {\n",
        "    let sql = \"SELECT *\n",
        "FROM t\";\n",
        "    let mut stmt = sql;\n",
        "    stmt\n",
        "}\n",
    );
    let mut file_diffs = vec![FileDiff {
        path: "example.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -3,0 +3,2 @@".to_string(),
            old_start: 3,
            old_lines: 1,
            new_start: 3,
            new_lines: 2,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Context,
                    content: "FROM t\";\n".to_string(),
                    old_lineno: Some(3),
                    new_lineno: Some(3),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: "    let mut stmt = sql;\n".to_string(),
                    old_lineno: None,
                    new_lineno: Some(4),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    let sides = vec![SideContent {
        old: Some(new_content.as_bytes().to_vec()),
        new: Some(new_content.as_bytes().to_vec()),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let context_line = &file_diffs[0].hunks[0].lines[0];
    assert!(
        context_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-string"),
        "context line inside the real string should carry syn-string, got {:?}",
        context_line.spans
    );

    let add_line = &file_diffs[0].hunks[0].lines[1];
    assert!(
        add_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "add line after the string closes should carry syn-keyword, got {:?}",
        add_line.spans
    );
}

// F3: old and new lines must not share one highlighter. A Delete line that
// opens an unclosed block comment must not bleed comment state into the
// neighboring Add line — they are parsed by two independent highlighters,
// one per side's real content.
#[test]
fn enrich_does_not_let_a_deleted_comment_opener_corrupt_the_neighboring_add_line() {
    let old_content = "fn main() {\n    let x = 1; /*\n}\n";
    let new_content = "fn main() {\n    let y = 2;\n}\n";
    let mut file_diffs = vec![FileDiff {
        path: "combo.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -2 +2 @@".to_string(),
            old_start: 2,
            old_lines: 1,
            new_start: 2,
            new_lines: 1,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Delete,
                    content: "    let x = 1; /*\n".to_string(),
                    old_lineno: Some(2),
                    new_lineno: None,
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: "    let y = 2;\n".to_string(),
                    old_lineno: None,
                    new_lineno: Some(2),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    let sides = vec![SideContent {
        old: Some(old_content.as_bytes().to_vec()),
        new: Some(new_content.as_bytes().to_vec()),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let add_line = &file_diffs[0].hunks[0].lines[1];
    assert!(
        add_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "add line must highlight as code, not inherit the old side's open comment, got {:?}",
        add_line.spans
    );
    assert!(
        add_line
            .spans
            .iter()
            .all(|s| s.syntax_class != "syn-comment"),
        "add line must carry no comment spans from the deleted line's neighbor, got {:?}",
        add_line.spans
    );
}

// F2: state must not bleed across hunks. The gap between two hunks in this
// file opens and closes a multi-line string; the second hunk starts after
// the gap closes it, so its line must highlight as code, not string.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn enrich_does_not_bleed_state_across_the_gap_between_two_hunks() {
    let content = concat!(
        "fn main() {\n",                     // 1
        "    let a = 1;\n",                  // 2 - hunk 1
        "    let sql = \"SELECT * FROM t\n", // 3 - gap (opens string)
        "WHERE x = 1\";\n",                  // 4 - gap (closes string)
        "    let mut z = 9;\n",              // 5 - hunk 2
        "}\n",                               // 6
    );
    let mut file_diffs = vec![FileDiff {
        path: "gap.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![
            DiffHunk {
                header: "@@ -2 +2 @@".to_string(),
                old_start: 2,
                old_lines: 1,
                new_start: 2,
                new_lines: 1,
                fingerprint: None,
                lines: vec![DiffLine {
                    origin: DiffOrigin::Context,
                    content: "    let a = 1;\n".to_string(),
                    old_lineno: Some(2),
                    new_lineno: Some(2),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                }],
            },
            DiffHunk {
                header: "@@ -5 +5 @@".to_string(),
                old_start: 5,
                old_lines: 1,
                new_start: 5,
                new_lines: 1,
                fingerprint: None,
                lines: vec![DiffLine {
                    origin: DiffOrigin::Context,
                    content: "    let mut z = 9;\n".to_string(),
                    old_lineno: Some(5),
                    new_lineno: Some(5),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                }],
            },
        ],
    }];
    let sides = vec![SideContent {
        old: Some(content.as_bytes().to_vec()),
        new: Some(content.as_bytes().to_vec()),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let second_hunk_line = &file_diffs[0].hunks[1].lines[0];
    assert!(
        second_hunk_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "line after the gap closes the string must highlight as code, got {:?}",
        second_hunk_line.spans
    );
    assert!(
        second_hunk_line
            .spans
            .iter()
            .all(|s| s.syntax_class != "syn-string"),
        "line after the gap closes the string must not still read as string, got {:?}",
        second_hunk_line.spans
    );
}

// Fallback: a side whose content could not be resolved at all (missing blob,
// unreadable file, bare repo, binary) contributes no syntax tokens — the
// precedent the markdown test already asserts for grammar refusal, pinned
// here for the "no content" reason instead.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn enrich_produces_no_syntax_spans_when_side_content_is_unavailable() {
    let mut file_diffs = vec![FileDiff {
        path: "missing.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -1 +1 @@".to_string(),
            old_start: 1,
            old_lines: 1,
            new_start: 1,
            new_lines: 1,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Delete,
                    content: "let x = 1;\n".to_string(),
                    old_lineno: Some(1),
                    new_lineno: None,
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: "let y = 2;\n".to_string(),
                    old_lineno: None,
                    new_lineno: Some(1),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    let sides = vec![SideContent::none()];

    enrich_file_diffs(&mut file_diffs, &sides);

    for hunk in &file_diffs[0].hunks {
        for line in &hunk.lines {
            assert!(
                line.spans.iter().all(|s| s.syntax_class.is_empty()),
                "unavailable side content must carry no syntax spans, got {:?}",
                line.spans
            );
            assert!(
                line.spans.iter().any(|s| s.emphasized),
                "word-diff emphasis must survive missing side content"
            );
        }
    }
}

// Alignment guard: a side line that disagrees with DiffLine.content (a
// filter or TOCTOU drift) loses syntax spans on that line alone — a
// correctly aligned neighbor is unaffected, and nothing panics.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn enrich_drops_syntax_only_on_the_line_that_disagrees_with_side_content() {
    let new_content = "fn main() {\n    let x = 1;\n    let y = 2;\n}\n";
    let mut file_diffs = vec![FileDiff {
        path: "drift.rs".to_string(),
        path_bytes: None,
        old_path: None,
        old_path_bytes: None,
        status: DiffStatus::Modified,
        is_binary: false,
        old_size: None,
        new_size: None,
        old_id: None,
        new_id: None,
        hunks: vec![DiffHunk {
            header: "@@ -2,2 +2,2 @@".to_string(),
            old_start: 2,
            old_lines: 2,
            new_start: 2,
            new_lines: 2,
            fingerprint: None,
            lines: vec![
                DiffLine {
                    origin: DiffOrigin::Add,
                    content: "    let x = 1;\n".to_string(),
                    old_lineno: None,
                    new_lineno: Some(2),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
                DiffLine {
                    origin: DiffOrigin::Add,
                    // Real line 3 is "    let y = 2;\n" — this drifted copy
                    // simulates a checkin-filter/TOCTOU mismatch.
                    content: "    let z = 2;\n".to_string(),
                    old_lineno: None,
                    new_lineno: Some(3),
                    spans: vec![],
                    pairing: LinePairing::Unknown,
                },
            ],
        }],
    }];
    let sides = vec![SideContent {
        old: None,
        new: Some(new_content.as_bytes().to_vec()),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let aligned_line = &file_diffs[0].hunks[0].lines[0];
    assert!(
        aligned_line
            .spans
            .iter()
            .any(|s| s.syntax_class == "syn-keyword"),
        "correctly aligned line must still get syntax spans, got {:?}",
        aligned_line.spans
    );

    let drifted_line = &file_diffs[0].hunks[0].lines[1];
    assert!(
        drifted_line.spans.iter().all(|s| s.syntax_class.is_empty()),
        "a line that disagrees with its side content must carry no syntax spans, got {:?}",
        drifted_line.spans
    );
}

// A block comment opened at line 1 is 400 lines above the only line the diff
// needs, far above the window. The line that opened it is read first, so the
// line is coloured as the comment it is.
#[test]
fn a_comment_opened_above_the_lookback_window_reaches_the_highlighted_line() {
    let needed = 400;
    let mut file_diffs = vec![rust_file_diff(vec![one_line_hunk(
        DiffOrigin::Add,
        needed,
        LET_LINE,
    )])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(600, &[(1, "/* an unterminated block comment")])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let line = &file_diffs[0].hunks[0].lines[0];
    assert_eq!(syntax_classes(line), ["syn-comment"]);
}

// The mirror: a string opened 100 lines above the needed line sits
// inside the window, so the parser is still inside it when it gets there.
#[test]
fn a_construct_opened_inside_the_lookback_window_does_reach_the_highlighted_line() {
    let needed = 400;
    let mut file_diffs = vec![rust_file_diff(vec![one_line_hunk(
        DiffOrigin::Add,
        needed,
        LET_LINE,
    )])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(600, &[(300, OPEN_STRING)])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let line = &file_diffs[0].hunks[0].lines[0];
    assert!(
        syntax_classes(line).contains(&"syn-string"),
        "a construct opened inside the window must reach the line, got {:?}",
        line.spans
    );
}

// Each side's windows are anchored on that side's own needed lines. A
// window computed from the other side's lines would start below the line
// this side needs, and the alignment guard would drop its spans in silence.
#[test]
fn each_side_takes_its_window_from_its_own_needed_lines() {
    let mut file_diffs = vec![rust_file_diff(vec![
        one_line_hunk(DiffOrigin::Delete, 300, LET_LINE),
        one_line_hunk(DiffOrigin::Add, 900, LET_LINE),
    ])];
    let sides = vec![SideContent {
        old: Some(rust_side(1000, &[])),
        new: Some(rust_side(1000, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let deleted = &file_diffs[0].hunks[0].lines[0];
    let added = &file_diffs[0].hunks[1].lines[0];
    assert!(
        syntax_classes(deleted).contains(&"syn-keyword"),
        "the old side must be parsed from its own needed minimum, got {:?}",
        deleted.spans
    );
    assert!(
        syntax_classes(added).contains(&"syn-keyword"),
        "the new side must be parsed from its own needed minimum, got {:?}",
        added.spans
    );
}

// The cap bounds how many lines a side parses, not how deep the deepest one
// sits, so one narrow hunk past the old 5,000-line limit is highlighted
// where it used to be served plain.
#[test]
fn a_narrow_change_far_below_the_old_cap_is_still_highlighted() {
    let mut file_diffs = vec![rust_file_diff(vec![one_line_hunk(
        DiffOrigin::Add,
        6_000,
        LET_LINE,
    )])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(6_200, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let line = &file_diffs[0].hunks[0].lines[0];
    assert!(
        syntax_classes(line).contains(&"syn-keyword"),
        "a narrow change past the old cap must be highlighted, got {:?}",
        line.spans
    );
}

// The other direction, and the reason the cap survives at all: an added
// file and a full-file view both need every line, so the window is the
// whole file and the parse it would cost is the one the cap refuses.
#[test]
fn a_side_whose_needed_lines_span_more_than_the_parse_cap_skips_syntax() {
    let lines: Vec<DiffLine> = (1..=6_000)
        .map(|lineno| DiffLine {
            origin: DiffOrigin::Add,
            content: format!("{LET_LINE}\n"),
            old_lineno: None,
            new_lineno: Some(lineno),
            spans: vec![],
            pairing: LinePairing::Unknown,
        })
        .collect();
    let mut file_diffs = vec![rust_file_diff(vec![DiffHunk {
        header: "@@ -0,0 +1,6000 @@".to_string(),
        old_start: 0,
        old_lines: 0,
        new_start: 1,
        new_lines: 6_000,
        fingerprint: None,
        lines,
    }])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(6_000, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let deepest = file_diffs[0].hunks[0].lines.last().unwrap();
    assert!(
        syntax_classes(deepest).is_empty(),
        "a side spanning more than the cap must carry no syntax spans, got {:?}",
        deepest.spans
    );
}

// Two narrow hunks at opposite ends of a long file each parse their own
// window, so the gap between them costs nothing and stays under the cap.
#[test]
fn narrow_changes_at_both_ends_of_a_file_past_the_cap_are_both_highlighted() {
    let mut file_diffs = vec![rust_file_diff(vec![
        one_line_hunk(DiffOrigin::Add, 3, LET_LINE),
        one_line_hunk(DiffOrigin::Add, 6_000, LET_LINE),
    ])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(6_200, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let top = &file_diffs[0].hunks[0].lines[0];
    let bottom = &file_diffs[0].hunks[1].lines[0];
    assert!(
        syntax_classes(top).contains(&"syn-keyword"),
        "the top change must be highlighted, got {:?}",
        top.spans
    );
    assert!(
        syntax_classes(bottom).contains(&"syn-keyword"),
        "the bottom change must be highlighted, got {:?}",
        bottom.spans
    );
}

// A far hunk starts its own parse at its lookback, so a construct the first
// hunk's window opened and never closed does not reach it.
#[test]
fn a_construct_left_open_near_the_top_does_not_reach_a_far_hunk() {
    let mut file_diffs = vec![rust_file_diff(vec![
        one_line_hunk(DiffOrigin::Add, 3, LET_LINE),
        one_line_hunk(DiffOrigin::Add, 4_000, LET_LINE),
    ])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(4_200, &[(1, OPEN_STRING)])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let far = &file_diffs[0].hunks[1].lines[0];
    assert!(
        !syntax_classes(far).contains(&"syn-string"),
        "a construct opened above the far hunk's window must not reach it, got {:?}",
        far.spans
    );
    assert!(
        syntax_classes(far).contains(&"syn-keyword"),
        "the far hunk must still be highlighted, got {:?}",
        far.spans
    );
}

// A needed line whose window starts on the line after the previous window
// ends is parsed in that same window, so a construct opened above the first
// hunk still colours the second.
#[test]
fn a_construct_reaches_a_hunk_whose_window_touches_the_one_above() {
    let first = 100;
    let second = first + SYNTAX_LOOKBACK_LINES + 1;
    let mut file_diffs = vec![rust_file_diff(vec![
        one_line_hunk(DiffOrigin::Add, first, LET_LINE),
        one_line_hunk(DiffOrigin::Add, second, LET_LINE),
    ])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(second + 10, &[(30, OPEN_STRING)])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let line = &file_diffs[0].hunks[1].lines[0];
    assert!(
        syntax_classes(line).contains(&"syn-string"),
        "a touching window must continue the parse above it, got {:?}",
        line.spans
    );
}

// One line further down, the second window starts past a gap line and
// parses from scratch, so the construct above does not reach it.
#[test]
fn a_construct_stops_at_a_gap_between_windows() {
    let first = 100;
    let second = first + SYNTAX_LOOKBACK_LINES + 2;
    let mut file_diffs = vec![rust_file_diff(vec![
        one_line_hunk(DiffOrigin::Add, first, LET_LINE),
        one_line_hunk(DiffOrigin::Add, second, LET_LINE),
    ])];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(second + 10, &[(30, OPEN_STRING)])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let line = &file_diffs[0].hunks[1].lines[0];
    assert!(
        syntax_classes(line).contains(&"syn-keyword"),
        "a window past a gap must start its own parse, got {:?}",
        line.spans
    );
}

// Consecutive needed lines merge into one window, so the cap counts each
// line they parse once rather than once per window that covers it.
#[test]
fn a_thousand_consecutive_needed_lines_are_highlighted() {
    let hunks = (1..=1_000)
        .map(|lineno| one_line_hunk(DiffOrigin::Add, lineno, LET_LINE))
        .collect();
    let mut file_diffs = vec![rust_file_diff(hunks)];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(1_000, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let last = &file_diffs[0].hunks[999].lines[0];
    assert!(
        syntax_classes(last).contains(&"syn-keyword"),
        "a 1,000-line run is under the cap and must be highlighted, got {:?}",
        last.spans
    );
}

// The cap is inclusive: a side parsing exactly its limit is highlighted,
// and one line more is refused.
#[test]
fn a_side_parsing_exactly_the_cap_is_highlighted_and_one_more_line_is_not() {
    let highlighted_at = |count: u32| {
        let hunks = (1..=count)
            .map(|lineno| one_line_hunk(DiffOrigin::Add, lineno, LET_LINE))
            .collect();
        let mut file_diffs = vec![rust_file_diff(hunks)];
        let sides = vec![SideContent {
            old: None,
            new: Some(rust_side(count, &[])),
        }];

        enrich_file_diffs(&mut file_diffs, &sides);

        !syntax_classes(&file_diffs[0].hunks[0].lines[0]).is_empty()
    };

    assert_eq!(
        (
            highlighted_at(MAX_SYNTAX_PARSE_LINES),
            highlighted_at(MAX_SYNTAX_PARSE_LINES + 1)
        ),
        (true, false)
    );
}

// The cap bounds the lines a side parses across all its windows, so many
// narrow hunks spread through a huge file are refused together.
#[test]
fn windows_that_together_exceed_the_parse_cap_skip_syntax() {
    let hunks = (1..=40)
        .map(|index| one_line_hunk(DiffOrigin::Add, index * 1_000, LET_LINE))
        .collect();
    let mut file_diffs = vec![rust_file_diff(hunks)];
    let sides = vec![SideContent {
        old: None,
        new: Some(rust_side(40_000, &[])),
    }];

    enrich_file_diffs(&mut file_diffs, &sides);

    let first = &file_diffs[0].hunks[0].lines[0];
    assert!(
        syntax_classes(first).is_empty(),
        "sides whose windows together exceed the cap must carry no syntax spans, got {:?}",
        first.spans
    );
}

mod in_a_file_that_embeds_another_language {
    use super::*;

    const CODE: &str = "const total = 1;";

    /// The classes of `line`, 400 lines into a file that starts with `opening` and repeats
    /// `filler` down to it.
    fn classes_far_below(path: &str, opening: &str, filler: &str, line: &str) -> Vec<String> {
        let mut lines: Vec<&str> = opening.lines().collect();
        lines.resize(399, filler);
        lines.push(line);
        let mut files = [FileDiff {
            path: path.to_owned(),
            ..rust_file_diff(vec![one_line_hunk(DiffOrigin::Add, 400, line)])
        }];

        enrich_file_diffs(
            &mut files,
            &[SideContent {
                old: None,
                new: Some(lines.join("\n").into_bytes()),
            }],
        );

        syntax_classes(&files[0].hunks[0].lines[0])
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn assert_keyword_coloured(path: &str, opening: &str) {
        let classes = classes_far_below(path, opening, CODE, CODE);

        assert!(
            classes.contains(&"syn-keyword".to_owned()),
            "got {classes:?}"
        );
    }

    #[test]
    fn colours_a_svelte_script_whose_tag_is_above_the_window() {
        assert_keyword_coloured("Panel.svelte", "<script lang=\"ts\">");
    }

    #[test]
    fn colours_a_script_whose_tag_spans_several_lines() {
        assert_keyword_coloured("Panel.vue", "<script\n  setup\n  lang=\"ts\"\n>");
    }

    #[test]
    fn colours_an_html_script() {
        assert_keyword_coloured("index.html", "<!doctype html>\n<html>\n  <script>");
    }

    #[test]
    fn colours_php_opened_at_the_top_of_the_file() {
        let line = "return new Total(1);";

        let classes = classes_far_below("Total.php", "<?php", line, line);

        assert!(
            classes.contains(&"syn-keyword".to_owned()),
            "got {classes:?}"
        );
    }

    #[test]
    fn reads_markup_after_the_script_closed() {
        let opening = "<script>\nconst total = 1;\n</script>";

        let classes = classes_far_below("Panel.svelte", opening, "<hr />", CODE);

        assert_eq!(classes, Vec::<String>::new());
    }
}

mod far_below_what_it_is_inside_of {
    use super::*;

    /// A method whose parameters and body stand on lines of their own, as most do.
    const METHOD: &str = "\tprivate async mayRemove(\n\t\tremover: Granter,\n\t): Promise<boolean> {\n\t\tconst grants = await this.grantsOf(remover);\n\n\t\treturn grants.mayRemove(remover.role);\n\t}\n\n";

    /// The classes of the last line that reads `line` in `text`, when it is all a diff shows.
    fn classes_alone(path: &str, text: &str, line: &str) -> Vec<String> {
        let number = text
            .lines()
            .collect::<Vec<_>>()
            .iter()
            .rposition(|l| *l == line);
        let number = u32::try_from(number.expect("the line is in the text") + 1).unwrap();
        let mut files = [FileDiff {
            path: path.to_owned(),
            ..rust_file_diff(vec![one_line_hunk(DiffOrigin::Add, number, line)])
        }];

        enrich_file_diffs(
            &mut files,
            &[SideContent {
                old: None,
                new: Some(text.as_bytes().to_vec()),
            }],
        );

        syntax_classes(&files[0].hunks[0].lines[0])
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn assert_statement_coloured(above: &str) {
        let text = format!("{above}{}}}\n", METHOD.repeat(60));

        let classes = classes_alone(
            "members.ts",
            &text,
            "\t\treturn grants.mayRemove(remover.role);",
        );

        assert_eq!(
            classes,
            [
                "syn-keyword",
                "syn-variable",
                "syn-function",
                "syn-variable",
                "syn-property"
            ]
        );
    }

    #[test]
    fn colours_a_statement_in_a_long_class() {
        assert_statement_coloured("export class MembersService {\n");
    }

    #[test]
    fn colours_a_statement_in_a_long_function_whose_parameters_span_lines() {
        let text = format!(
            "export async function load(\n\tid: string,\n): Promise<void> {{\n{}\tif (id) return;\n}}\n",
            "\tawait read(id);\n".repeat(400)
        );

        assert_eq!(
            classes_alone("load.ts", &text, "\tif (id) return;"),
            ["syn-keyword", "syn-variable", "syn-keyword"]
        );
    }

    #[test]
    fn colours_code_below_a_window_that_starts_on_a_closing_tag() {
        let page = "function Page() {\n\treturn (\n\t\t<div\n\t\t\tid=\"page\"\n\t\t>\n";
        let rest = "\t\t</div>\n\t);\n}\n\nfunction count(n) {\n";
        let below = usize::try_from(SYNTAX_LOOKBACK_LINES).unwrap() - rest.lines().count();
        let text = format!(
            "{page}{}{rest}{}\treturn 3;\n}}\n",
            "\t\t\t<hr />\n".repeat(400),
            "\tn += 1;\n".repeat(below)
        );

        assert_eq!(
            classes_alone("Page.jsx", &text, "\treturn 3;"),
            ["syn-keyword", "syn-number"]
        );
    }

    #[test]
    fn colours_a_statement_below_a_quoted_comment_marker() {
        assert_statement_coloured("const SOURCES = \"src/*\";\n\nexport class MembersService {\n");
    }

    #[test]
    fn colours_a_statement_below_a_marker_in_a_line_comment() {
        assert_statement_coloured("// reads src/* and `\nexport class MembersService {\n");
    }

    #[test]
    fn colours_a_statement_below_unindented_text_in_a_string() {
        let query = format!("\tstatic QUERY = `\n{}\\`\n`;\n\n", "SELECT {\n".repeat(9));

        assert_statement_coloured(&format!("export class MembersService {{\n{query}"));
    }

    #[test]
    fn colours_a_statement_below_a_long_string_the_window_starts_in() {
        let text = format!(
            "export class MembersService {{\n\tstatic QUERY = `\n{}`;\n\n{METHOD}}}\n",
            "SELECT 1;\n".repeat(400)
        );

        assert_eq!(
            classes_alone(
                "members.ts",
                &text,
                "\t\tconst grants = await this.grantsOf(remover);"
            ),
            [
                "syn-keyword",
                "syn-variable",
                "syn-keyword",
                "syn-variable",
                "syn-function",
                "syn-variable"
            ]
        );
    }

    #[test]
    fn colours_a_script_below_a_lone_marker_in_the_markup() {
        let text = format!(
            "Reads every src/*\n<script>\n{}return 1;\n</script>\n",
            "total += 1;\n".repeat(400)
        );

        assert_eq!(
            classes_alone("index.html", &text, "return 1;"),
            ["syn-keyword", "syn-number"]
        );
    }

    #[test]
    fn colours_a_line_of_a_long_template_string_as_a_string() {
        let text = format!(
            "const query = `\n{}return 1;\n`;\n",
            "select 1;\n".repeat(400)
        );

        assert_eq!(
            classes_alone("query.ts", &text, "return 1;"),
            ["syn-string"]
        );
    }

    #[test]
    fn colours_a_line_of_a_long_docstring_as_a_comment() {
        let text = format!(
            "def total():\n    \"\"\"\n{}    return 1\n    \"\"\"\n",
            "    It adds.\n".repeat(400)
        );

        assert_eq!(
            classes_alone("total.py", &text, "    return 1"),
            ["syn-comment"]
        );
    }

    #[test]
    fn colours_code_below_a_docstring_that_closed() {
        let text = format!(
            "\"\"\"\nTotals.\n\"\"\"\n\n{}def total(): return 1\n",
            "count = 1\n".repeat(400)
        );

        let classes = classes_alone("total.py", &text, "def total(): return 1");

        assert!(
            classes.contains(&"syn-keyword".to_owned()),
            "got {classes:?}"
        );
    }

    #[test]
    fn colours_a_key_in_a_long_json_object() {
        let text = format!("{{\n{}  \"last\": 1\n}}\n", "  \"key\": 1,\n".repeat(400));

        assert_eq!(
            classes_alone("package.json", &text, "  \"last\": 1"),
            ["syn-property", "syn-number"]
        );
    }
}
