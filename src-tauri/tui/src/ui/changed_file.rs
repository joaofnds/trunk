use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use trunk_git::status::{Change, ChangedFile};

use super::fit::clipped;
use crate::shown_path::shown_path;
use crate::theme;

pub(super) fn file_line(file: &ChangedFile, width: usize) -> Line<'static> {
    let path = shown_path(&file.path);
    let old_path = file.old_path.as_ref().map(shown_path);
    let (directory, name) = split_path(&path);
    let previous = old_path.as_deref().map(split_path);
    let left_directory = previous
        .map(|(old_directory, _)| old_directory)
        .filter(|&old_directory| old_directory != directory);

    let mut spans = vec![badge(file.change), Span::raw(" ")];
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
    if let Some(old_directory) = left_directory {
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

fn badge(change: Change) -> Span<'static> {
    const TYPE_CHANGED: Color = theme::lane(3);

    let (letter, colour) = match change {
        Change::New => ('A', theme::SUCCESS),
        Change::Modified => ('M', theme::WARNING),
        Change::Deleted => ('D', theme::DANGER),
        Change::Renamed => ('R', theme::INFO),
        Change::Typechange => ('T', TYPE_CHANGED),
        Change::Conflicted => ('C', theme::WARNING),
    };

    Span::styled(
        format!(" {letter} "),
        Style::new()
            .fg(colour)
            .bg(theme::badge_tint(colour))
            .add_modifier(Modifier::BOLD),
    )
}

fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}
