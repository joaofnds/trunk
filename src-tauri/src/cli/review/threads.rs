use super::json::{self, ThreadLine};
use super::output::{Format, print};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::doc;
use trunk_review::reviewdb::threads::{self, Thread};
use trunk_review::reviewdb::{Store, visible};
use trunk_review::target::{Scope, Target};
use trunk_review::thread_state::ThreadState;

pub(super) fn threads(
    store: &Store,
    canonical: &Path,
    review: &str,
    state: Option<ThreadState>,
    format: Format,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    let (review, mut listed) = store.read(|conn| {
        let review = visible::review(conn, canonical, review)?;
        let listed = threads::list_for_review(conn, &review.id, Channel::Agent)?;
        Ok((review, listed))
    })?;
    listed.retain(|thread| state.is_none_or(|wanted| thread.state == wanted));

    let text = match format {
        Format::Text => index(&listed),
        Format::Json => listed
            .iter()
            .map(|thread| json::line(&ThreadLine::of(&review.id, thread)))
            .collect::<Result<String, TrunkError>>()?,
    };

    print(out, &text)
}

fn index(threads: &[Thread]) -> String {
    threads.iter().fold(String::new(), |mut out, t| {
        let _ = writeln!(
            out,
            "- {id} {state}{stale} {location}: {summary}",
            id = t.id,
            state = t.state.as_str(),
            stale = doc::stale_marker(t.stale),
            location = doc::sanitize_heading_text(&thread_location(t)),
            summary = first_line(&t.text),
        );
        out
    })
}

fn thread_location(thread: &Thread) -> String {
    match &thread.target {
        Target::Diff { anchor, scope } => code_location(
            &anchor.lines.file_path,
            anchor.lines.start_line,
            anchor.lines.end_line,
            *scope,
        ),
        Target::CurrentFile { pin, scope } => {
            code_location(&pin.file_path, pin.start_line, pin.end_line, *scope)
        }
        Target::Commit(oid) => oid.short(),
        Target::None => "no target".to_string(),
    }
}

fn code_location(file: &str, start_line: u32, end_line: u32, scope: Scope) -> String {
    match scope {
        Scope::WholeFile => format!("{file} (whole file)"),
        Scope::Lines => format!("{file}:{start_line}-{end_line}"),
    }
}

/// The comment's opening line, so one thread is one line of the index however
/// long the comment runs. `lines` splits on `\n` and leaves a lone `\r`,
/// which a terminal renders by returning to the start of the line and
/// overwriting what the index already printed, so the result goes through
/// the same sanitizer as the location.
fn first_line(text: &str) -> String {
    doc::sanitize_heading_text(text.lines().next().unwrap_or("").trim())
}
