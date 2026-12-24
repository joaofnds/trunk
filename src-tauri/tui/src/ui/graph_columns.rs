//! The graph pane's columns: how wide each one is and which the room leaves out.

use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use super::GAP;
use super::fit::fit;
use crate::theme;

pub(super) const REF_WIDTH: usize = 18;
const AUTHOR_WIDTH: usize = 22;
const BADGE_WIDTH: usize = 4;
/// The least of a name worth showing beside the initials: " Abc…", the room the GUI's
/// `authorShowsName` asks for.
const NAME_FLOOR: usize = 5;
const DATE_WIDTH: usize = 9;
/// A short hash, as the GUI sizes its SHA column to `0000000`.
pub(super) const SHA_WIDTH: usize = 7;
const MESSAGE_FLOOR: usize = 24;

/// The cells the graph pane has, and how many of them its rails take.
pub(super) struct Widths {
    pub(super) pane: usize,
    pub(super) rails: usize,
}

/// The graph pane's column widths. A `None` date or SHA is a hidden column.
#[derive(Clone, Copy)]
pub(super) struct Columns {
    pub(super) rails: usize,
    pub(super) message: usize,
    pub(super) author: usize,
    pub(super) date: Option<usize>,
    pub(super) sha: Option<usize>,
}

impl Columns {
    /// The columns that fit in the pane beside its rails. The message keeps
    /// `MESSAGE_FLOOR` while the author narrows toward its initials, as the GUI's
    /// `shareBudget` narrows Author to leave Message its fit, and shows no name when only
    /// a sliver of one would fit. When even the initials leave the message too little,
    /// the SHA and then the date are dropped, before the message shrinks.
    pub(super) fn sized(Widths { pane, rails }: Widths) -> Self {
        let candidates = [
            (Some(DATE_WIDTH), Some(SHA_WIDTH)),
            (Some(DATE_WIDTH), None),
            (None, None),
        ];
        let sized = candidates.map(|(date, sha)| {
            let mut columns = Self {
                rails,
                message: 0,
                author: 0,
                date,
                sha,
            };
            let others = REF_WIDTH + 2 * GAP.len() + rails + columns.trailing();
            let room = pane.saturating_sub(others + MESSAGE_FLOOR);
            columns.author = if room >= BADGE_WIDTH + NAME_FLOOR {
                room.min(AUTHOR_WIDTH)
            } else {
                BADGE_WIDTH
            };
            columns.message = pane.saturating_sub(others + columns.author);
            columns
        });
        let [.., narrowest] = sized;

        sized
            .into_iter()
            .find(|columns| columns.message >= MESSAGE_FLOOR)
            .unwrap_or(narrowest)
    }

    /// The cells right of the message: the author, the date and the SHA, with their gaps.
    pub(super) fn trailing(&self) -> usize {
        [Some(self.author), self.date, self.sha]
            .into_iter()
            .flatten()
            .map(|width| GAP.len() + width)
            .sum()
    }
}

pub(super) fn header_line(columns: &Columns) -> Line<'static> {
    let mut titles = vec![
        fit(" BRANCH/TAG", REF_WIDTH),
        fit("GRAPH", columns.rails),
        fit("MESSAGE", columns.message),
        fit(
            if columns.author < "AUTHOR".len() {
                "BY"
            } else {
                "AUTHOR"
            },
            columns.author,
        ),
    ];
    if let Some(width) = columns.date {
        titles.push(fit("DATE", width));
    }
    if let Some(width) = columns.sha {
        titles.push(fit("SHA", width));
    }
    let text = titles.join(GAP);

    Line::styled(
        text,
        Style::new()
            .fg(theme::TEXT_SUBTLE)
            .add_modifier(Modifier::BOLD),
    )
}
