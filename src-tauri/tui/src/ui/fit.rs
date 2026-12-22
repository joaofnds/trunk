//! Text made to fit the cells there are for it.

use ratatui::buffer::CellWidth;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

/// `text` cut or padded to exactly `width` display cells.
pub(super) fn fit(text: &str, width: usize) -> String {
    let cut = truncate(text, width);
    let padding = width.saturating_sub(cells(&cut));

    format!("{cut}{}", " ".repeat(padding))
}

/// `text` cut to `width` display cells, ending in `…` when cut.
pub(super) fn truncate(text: &str, width: usize) -> String {
    if cells(text) <= width {
        return text.to_owned();
    }

    let mut cut = String::new();
    let mut used = 0;
    for (grapheme, grapheme_width) in graphemes(text) {
        if used + grapheme_width + 1 > width {
            break;
        }
        cut.push_str(grapheme);
        used += grapheme_width;
    }
    if width > 0 {
        cut.push('…');
    }

    cut
}

/// `spans` cut to `width` cells, the last one shown ending in `…` when cut.
pub(super) fn clipped(spans: Vec<Span<'static>>, width: usize) -> Line<'static> {
    let mut used = 0;
    let mut kept = Vec::new();
    for span in spans {
        let span_width = cells(&span.content);
        if used + span_width <= width {
            used += span_width;
            kept.push(span);
            continue;
        }
        let room = width - used;
        if room > 0 {
            kept.push(Span::styled(truncate(&span.content, room), span.style));
        }
        break;
    }

    Line::from(kept)
}

/// The end of `text` that fits in `width` cells.
pub(super) fn tail(text: &str, width: usize) -> &str {
    let mut used = 0;
    let mut start = text.len();
    for (index, grapheme) in text.grapheme_indices(true).rev() {
        used += usize::from(grapheme.cell_width());
        if used > width {
            break;
        }
        start = index;
    }

    &text[start..]
}

pub(super) fn text_lines(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    wrap(text, width)
        .into_iter()
        .map(|line| Line::styled(line, style))
        .collect()
}

/// `text` broken into lines of at most `width` cells at its spaces, a word wider than
/// that broken wherever it must be. Each line of `text` starts a line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }

    let mut lines = Vec::new();
    for paragraph in text.replace('\t', "    ").lines() {
        let mut line = String::new();
        let mut used = 0;
        for (index, word) in paragraph.split(' ').enumerate() {
            let word_width = cells(word);
            if index > 0 && used + 1 + word_width <= width {
                line.push(' ');
                line.push_str(word);
                used += 1 + word_width;
                continue;
            }
            if index > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            for (grapheme, grapheme_width) in graphemes(word) {
                if used + grapheme_width > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                line.push_str(grapheme);
                used += grapheme_width;
            }
        }
        lines.push(line);
    }

    lines
}

/// The cells `text` takes once ratatui draws it.
pub(super) fn cells(text: &str) -> usize {
    graphemes(text).map(|(_, width)| width).sum()
}

/// The graphemes ratatui draws from `text`, each with the cells it takes. Ratatui drops a
/// grapheme holding a control character and places the rest whole, so measuring by
/// `char` would disagree with it wherever a cluster's width is not its chars' sum.
fn graphemes(text: &str) -> impl Iterator<Item = (&str, usize)> {
    text.graphemes(true)
        .filter(|grapheme| !grapheme.contains(char::is_control))
        .map(|grapheme| (grapheme, usize::from(grapheme.cell_width())))
}
