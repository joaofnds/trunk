use super::*;

#[test]
fn the_spans_cover_the_whole_line() {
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

    let merged = spans_of("fn main() ", &syntax, &[]);

    assert_eq!(merged[0].start, 0);
    assert_eq!(merged.last().unwrap().end, 10);
    assert!(merged.windows(2).all(|pair| pair[0].end == pair[1].start));
}

#[test]
fn a_span_ends_where_either_a_token_or_a_word_does() {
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
    let words = [WordSpan { start: 2, end: 7 }];

    let merged = spans_of("xlet \"a\" ", &tokens, &words);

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
fn an_empty_line_has_no_spans() {
    assert_eq!(spans_of("", &[], &[]), []);
}

#[test]
fn a_character_of_three_bytes_takes_one_offset() {
    assert_eq!(offsets("日本語 code", 10..14), [(0, 4), (4, 8)]);
}

#[test]
fn a_character_of_four_bytes_takes_two_offsets() {
    assert_eq!(offsets("👍 code", 5..9), [(0, 3), (3, 7)]);
}

#[test]
fn a_plain_character_takes_one_offset() {
    assert_eq!(offsets("some code", 5..9), [(0, 5), (5, 9)]);
}

fn offsets(line: &str, word: Range<u32>) -> Vec<(u32, u32)> {
    let words = [WordSpan {
        start: word.start,
        end: word.end,
    }];

    spans_of(line, &[], &words)
        .iter()
        .map(|span| (span.start, span.end))
        .collect()
}
