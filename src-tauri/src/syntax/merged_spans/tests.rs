use super::*;

#[test]
fn merge_spans_covers_full_range() {
    let syntax = vec![
        SyntaxToken {
            start: 0,
            end: 2,
            scope: "syn-keyword",
        },
        SyntaxToken {
            start: 3,
            end: 7,
            scope: "syn-function",
        },
    ];
    let word = vec![];
    let merged = merge_spans(&syntax, &word, 10);

    // Should cover 0..10 with no gaps
    assert_eq!(merged[0].start, 0);
    assert_eq!(merged.last().unwrap().end, 10);
    for w in merged.windows(2) {
        assert_eq!(w[0].end, w[1].start, "No gaps between merged spans");
    }
}

#[test]
fn merge_spans_with_emphasis() {
    let syntax = vec![SyntaxToken {
        start: 0,
        end: 5,
        scope: "syn-keyword",
    }];
    let word = vec![
        WordSpan {
            start: 0,
            end: 3,
            emphasized: false,
        },
        WordSpan {
            start: 3,
            end: 5,
            emphasized: true,
        },
    ];
    let merged = merge_spans(&syntax, &word, 5);

    // Should have at least 2 spans due to word span boundary at 3
    let emph_spans: Vec<_> = merged.iter().filter(|s| s.emphasized).collect();
    assert!(
        !emph_spans.is_empty(),
        "Should have emphasized spans from word diff"
    );
    // The emphasized span should also carry the syntax class
    for s in &emph_spans {
        assert_eq!(s.syntax_class, "syn-keyword");
    }
}

#[test]
fn merge_spans_breaks_where_either_a_token_or_a_word_does() {
    let tokens = [
        SyntaxToken {
            start: 1,
            end: 4,
            scope: "syn-keyword",
        },
        SyntaxToken {
            start: 6,
            end: 8,
            scope: "syn-string",
        },
    ];
    let words = [
        WordSpan {
            start: 0,
            end: 2,
            emphasized: false,
        },
        WordSpan {
            start: 2,
            end: 7,
            emphasized: true,
        },
    ];

    let merged = merge_spans(&tokens, &words, 9);

    let shown: Vec<_> = merged
        .iter()
        .map(|span| {
            (
                span.start,
                span.end,
                span.syntax_class.as_str(),
                span.emphasized,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (0, 1, "", false),
            (1, 2, "syn-keyword", false),
            (2, 4, "syn-keyword", true),
            (4, 6, "", true),
            (6, 7, "syn-string", true),
            (7, 8, "syn-string", false),
            (8, 9, "", false),
        ]
    );
}

#[test]
fn merge_spans_empty_content() {
    let merged = merge_spans(&[], &[], 0);
    assert!(merged.is_empty(), "Empty content should produce no spans");
}

fn span_at(start: u32, end: u32) -> MergedSpan {
    MergedSpan {
        start,
        end,
        syntax_class: String::new(),
        emphasized: false,
    }
}

// Each CJK character is 3 UTF-8 bytes but 1 UTF-16 unit, so byte offsets
// triple-count what JS counts once.
#[test]
fn utf16_conversion_counts_cjk_as_one_unit() {
    let content = "日本語 code";
    let mut spans = vec![span_at(0, 9), span_at(9, 14)];

    merged_spans_to_utf16(&mut spans, content);

    assert_eq!((spans[0].start, spans[0].end), (0, 3));
    assert_eq!((spans[1].start, spans[1].end), (3, 8));
}

#[test]
fn utf16_conversion_leaves_ascii_offsets_alone() {
    let content = "plain ascii";
    let mut spans = vec![span_at(0, 5), span_at(5, 11)];

    merged_spans_to_utf16(&mut spans, content);

    assert_eq!((spans[0].start, spans[0].end), (0, 5));
    assert_eq!((spans[1].start, spans[1].end), (5, 11));
}
