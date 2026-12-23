//! A changed file on one line, as the detail pane lists it and the diff heads itself.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use trunk_git::status::Change;

use super::fit::clipped;
use crate::detail::ChangedFile;
use crate::theme;

/// A changed file in the GUI's default "filename first" style: its status letter, its
/// name, then its folder muted. A rename names the old file before the new one, and a
/// move names both folders.
pub(super) fn file_line(file: &ChangedFile, width: usize) -> Line<'static> {
    let (letter, colour) = match file.change {
        Change::New => ('A', theme::SUCCESS),
        Change::Modified => ('M', theme::WARNING),
        Change::Deleted => ('D', theme::DANGER),
        Change::Renamed => ('R', theme::INFO),
        Change::Typechange => ('T', theme::lane(3)),
        Change::Conflicted => ('C', theme::WARNING),
    };
    let path = file.path.to_string();
    let old_path = file.old_path.as_ref().map(ToString::to_string);
    let (directory, name) = split_path(&path);
    let previous = old_path.as_deref().map(split_path);
    let moved = previous.is_some_and(|(old_directory, _)| old_directory != directory);

    let mut spans = vec![
        Span::styled(
            format!(" {letter} "),
            Style::new()
                .fg(colour)
                .bg(theme::over_panel(colour, 6))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];
    if let Some((_, old_name)) = previous.filter(|&(_, old_name)| old_name != name) {
        spans.push(Span::styled(
            old_name.to_owned(),
            Style::new().fg(theme::TEXT),
        ));
        spans.push(Span::styled(" → ", Style::new().fg(theme::TEXT_SUBTLE)));
    }
    spans.push(Span::styled(
        name.to_owned(),
        Style::new().fg(theme::TEXT).add_modifier(Modifier::BOLD),
    ));

    let muted = Style::new().fg(theme::TEXT_MUTED);
    if let Some((old_directory, _)) = previous.filter(|_| moved) {
        let folder = |directory: &str| {
            if directory.is_empty() {
                "./".to_owned()
            } else {
                format!("{directory}/")
            }
        };
        spans.push(Span::styled(format!(" {}", folder(old_directory)), muted));
        spans.push(Span::styled(" → ", Style::new().fg(theme::TEXT_SUBTLE)));
        spans.push(Span::styled(folder(directory), muted));
    } else if !directory.is_empty() {
        spans.push(Span::styled(format!(" {directory}"), muted));
    }

    clipped(spans, width)
}

/// A path's folder and file name, the folder empty at the root.
fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}
