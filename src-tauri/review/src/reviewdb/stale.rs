//! Whether a thread still describes the code it was written against.
//!
//! Four rules. A snapshot-anchored thread is stale once the repo has moved
//! past the snapshot it names. A thread anchored to an oid the repository no
//! longer holds is stale whatever that oid was, because the code it describes
//! is unrecoverable and the excerpt is the only surviving copy. A thread that
//! followed its commit through a rewrite which changed its own lines is stale
//! while that holds (`follow`). A current-file
//! thread is stale once its pinned block occurs nowhere in the file (for one
//! about the whole file, once the file differs from it by a byte), and fresh
//! again the moment the content returns — the spec's branch-switch example,
//! which supersession can never undo.
//!
//! Whether an oid is a snapshot is Trunk's own record: `minted_snapshots`, and
//! for an oid a thread or draft named before that record existed,
//! `legacy_snapshot_candidates`, where the commit's author decides unless the
//! mint record holds the oid too. Both are read here in the same read as the
//! threads and handed to the caller as each anchor's `Provenance` (TRUNK-193).
//! Whether a snapshot is still current is deliberately not decided here,
//! because that is a question about the repository as it stands now, not about
//! anything the store recorded. The caller answers it, and passes in the
//! verdict.
//!
//! `repo_snapshots` is the wrong yardstick for the second question and reading
//! it here was a defect: it moves only when a comment is submitted, so it names
//! the very snapshot the thread anchors to, and no thread would ever read as
//! superseded.

use super::minted::Provenance;
use super::{Store, repo_key, sqlite_error};
use crate::types::ContentPin;
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use trunk_git::error::{Code, TrunkError};

type RecomputeGenerations = Mutex<HashMap<GenerationKey, Weak<Mutex<ObservationGeneration>>>>;

#[derive(Clone, Copy, Default)]
struct ObservationGeneration {
    local: u64,
    refs: u64,
}

#[derive(Clone, Copy)]
enum ObservationKind {
    Local,
    Refs,
}

#[derive(Hash, PartialEq, Eq)]
struct GenerationKey {
    data_dir: Box<Path>,
    repo_path: Box<Path>,
}

/// Where a thread's anchor oid stands against the repository right now.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SnapshotStanding {
    /// A snapshot capturing what the repo would capture now.
    Current,
    /// A snapshot of a state the repo has moved past.
    Superseded,
    /// An oid this repository holds no commit for. Collection is the cause in
    /// practice, but the check cannot tell that from an oid naming a tree, a
    /// blob, or an object this repo never held. Either way the code the thread
    /// was written against is unreachable, so this is the most stale a thread
    /// can be. A commit that is present and will not read is not this, and the
    /// caller fails the pass on it.
    Collected,
    /// A real commit, which never goes stale. Also where an oid that will not
    /// parse lands: a corrupt row is not a collected object, and reporting
    /// unrecoverable code for a malformed record would point the same dangerous
    /// way `Collected` exists to fix.
    NotASnapshot,
}

/// Recompute `stale` for every thread of `repo_path`, returning how many rows
/// changed value.
///
/// `standing` receives each anchor oid with its `Provenance`, read in the same
/// store read as the threads, so the callback never needs the store: calling
/// back into it from there would deadlock on the store's mutex.
///
/// The count is what lets the caller stay quiet: a pass that changed nothing
/// must not bump the store revision, or every unrelated `.git` write would
/// refetch every thread in the panel.
///
/// # Errors
///
/// Returns the `SQLite` error when a query or a write fails, or the repository
/// error returned by `standing`.
///
/// # Panics
///
/// Panics when the process-wide per-repository generation is poisoned.
pub fn recompute(
    store: &Store,
    repo_path: &Path,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Option<String>,
) -> Result<usize, TrunkError> {
    let generation_clock = generation_clock(store, repo_path);
    let generation = {
        let mut current = generation_clock.lock().unwrap();
        current.local = current.local.wrapping_add(1);
        current.refs = current.refs.wrapping_add(1);
        *current
    };
    let rows = store.read(|conn| rows(conn, repo_path))?;
    let mut changes = plan(rows, standing, read_file)?;

    // Hold the generation only across the short store write. A newer pass can
    // invalidate this observation while repository I/O is in flight, but can
    // never start between this check and the write it protects.
    let current = generation_clock.lock().unwrap();
    changes.retain(|change| match change.observation {
        ObservationKind::Local => current.local == generation.local,
        ObservationKind::Refs => current.refs == generation.refs,
    });

    let result = store.write_if(|tx| apply(tx, &changes), |changed| *changed > 0);
    drop(current);
    result
}

/// Refresh only real-commit availability. `None` preserves a snapshot marker;
/// file pins are never observed. A refs pass cannot cancel a local observation.
/// # Errors
/// Returns a store or repository observation error.
/// # Panics
/// Panics when the repository generation lock is poisoned.
pub fn recompute_refs(
    store: &Store,
    repo_path: &Path,
    stale_anchor: &impl Fn(&str, Provenance) -> Result<Option<bool>, TrunkError>,
) -> Result<usize, TrunkError> {
    let clock = generation_clock(store, repo_path);
    let generation = {
        let mut current = clock.lock().unwrap();
        current.refs = current.refs.wrapping_add(1);
        current.refs
    };
    let rows = store.read(|conn| rows(conn, repo_path))?;
    let mut changes = Vec::new();

    for row in rows {
        if row.pin.is_some() {
            continue;
        }

        let Some(oid) = row.commit_oid.as_deref() else {
            continue;
        };

        let Some(is_stale) = stale_anchor(oid, row.provenance)? else {
            continue;
        };
        let is_stale = is_stale || row.code_changed;

        if is_stale != row.was_stale {
            changes.push(StaleChange {
                id: row.id,
                is_stale,
                resolved_start_line: row.resolved_start_line,
                was_stale: row.was_stale,
                was_resolved_start_line: row.resolved_start_line,
                observation: ObservationKind::Refs,
            });
        }
    }

    let current = clock.lock().unwrap();
    if current.refs != generation {
        return Ok(0);
    }

    let result = store.write_quiet(|tx| apply(tx, &changes));
    drop(current);

    result
}

/// The latest observation started for each repository. The registry keeps weak
/// entries so closing a repository leaves no permanent process state behind.
fn generation_clock(store: &Store, repo_path: &Path) -> Arc<Mutex<ObservationGeneration>> {
    static GENERATIONS: OnceLock<RecomputeGenerations> = OnceLock::new();

    let key = GenerationKey {
        data_dir: store.data_dir.clone().into_boxed_path(),
        repo_path: repo_path.into(),
    };
    let mut generations = GENERATIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap();
    generations.retain(|_, generation| generation.strong_count() > 0);
    if let Some(generation) = generations.get(&key).and_then(Weak::upgrade) {
        return generation;
    }

    let generation = Arc::new(Mutex::new(ObservationGeneration::default()));
    generations.insert(key, Arc::downgrade(&generation));

    generation
}

/// Decide the required updates without holding the process-wide store mutex or
/// a SQLite transaction. Repository observation can traverse the whole
/// worktree, so keeping it outside both is what lets unrelated review writes
/// continue while a background refresh is running.
fn plan(
    rows: Vec<StaleRow>,
    standing: &impl Fn(&str, Provenance) -> Result<SnapshotStanding, TrunkError>,
    read_file: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<StaleChange>, TrunkError> {
    let mut changes = Vec::new();
    for row in rows {
        let observed = row.pin.as_ref().map(|pin| observe(pin, read_file));
        let (is_stale, observation) = match &observed {
            Some(pin) => (pin.stale, ObservationKind::Local),
            None => match row.commit_oid.as_deref() {
                Some(oid) => {
                    let state = standing(oid, row.provenance)?;
                    let observation = if state == SnapshotStanding::NotASnapshot
                        || (state == SnapshotStanding::Collected
                            && row.provenance == Provenance::Unrecorded)
                    {
                        ObservationKind::Refs
                    } else {
                        ObservationKind::Local
                    };
                    (
                        row.code_changed
                            || matches!(
                                state,
                                SnapshotStanding::Superseded | SnapshotStanding::Collected
                            ),
                        observation,
                    )
                }
                None => (false, ObservationKind::Local),
            },
        };
        let resolved_line = observed.and_then(|pin| pin.line);
        if is_stale == row.was_stale && resolved_line == row.resolved_start_line {
            continue;
        }

        changes.push(StaleChange {
            id: row.id,
            is_stale,
            resolved_start_line: resolved_line,
            was_stale: row.was_stale,
            was_resolved_start_line: row.resolved_start_line,
            observation,
        });
    }

    Ok(changes)
}

/// Apply only observations whose row still has the state that was read. A
/// concurrent external writer may have changed or removed the row while this
/// pass inspected the repository; that newer state must not be overwritten.
fn apply(conn: &Connection, changes: &[StaleChange]) -> Result<usize, TrunkError> {
    let mut applied = 0;
    for change in changes {
        applied += conn
            .execute(
                "UPDATE threads
                 SET stale = ?2, resolved_start_line = ?3
                 WHERE id = ?1 AND stale = ?4 AND resolved_start_line IS ?5",
                rusqlite::params![
                    change.id,
                    i64::from(change.is_stale),
                    change.resolved_start_line.map(i64::from),
                    i64::from(change.was_stale),
                    change.was_resolved_start_line.map(i64::from),
                ],
            )
            .map_err(sqlite_error)?;
    }

    Ok(applied)
}

/// A thread's staleness inputs: the content pin when it has one, and the anchor
/// oid otherwise.
struct StaleRow {
    id: String,
    commit_oid: Option<String>,
    provenance: Provenance,
    pin: Option<PinRef>,
    was_stale: bool,
    resolved_start_line: Option<u32>,
    /// A follow left the thread's own code different from the code it was
    /// written on, so it is stale while its commit exists.
    code_changed: bool,
}

/// A decision paired with the row state it was based on. The old state makes
/// the write optimistic: a newer concurrent decision wins instead of being
/// silently replaced.
struct StaleChange {
    id: String,
    is_stale: bool,
    resolved_start_line: Option<u32>,
    was_stale: bool,
    was_resolved_start_line: Option<u32>,
    observation: ObservationKind,
}

/// What the block search needs from a row. Not the full `ContentPin`: the
/// display range plays no part in deciding staleness.
struct PinRef {
    file_path: String,
    block: String,
    ordinal: u32,
    whole_file: bool,
}

/// The 1-based line the `ordinal`-th occurrence of `block` starts on, or `None`
/// when the block occurs nowhere in the file.
///
/// `None` is the whole staleness rule for a current-file thread: block presence
/// alone. An occurrence surviving anywhere keeps the thread fresh, so deleting
/// the very lines the user anchored to raises no marker while a byte-identical
/// twin remains. That is a disclosed bend of the spec and it is deliberate:
/// the comment still displays against text it truthfully describes.
///
/// Fewer occurrences than the ordinal renders at the last one. The ordinal is a
/// display hint and never an input to the presence decision, because deleting an
/// EARLIER twin would otherwise mark a thread stale, and an edit elsewhere in
/// the file is not staleness.
///
/// Both sides are line-ending normalised. `comrak` counts a lone CR as a line
/// ending while `str::lines` is LF-only, so without this a CRLF file never
/// matches a block pinned from its own content.
fn find_block(text: &str, block: &str, ordinal: u32) -> Option<u32> {
    let text = normalize_endings(text);
    let block = normalize_endings(block);
    let lines: Vec<&str> = text.lines().collect();
    let starts = occurrences(&lines, &block);
    let index = (ordinal as usize).min(starts.len().checked_sub(1)?);

    u32::try_from(starts[index] + 1).ok()
}

/// What the working tree says about one content pin.
struct PinObservation {
    stale: bool,
    line: Option<u32>,
}

/// A pin about the whole file is stale after any edit, byte for byte, because
/// it cannot say which edit it is about. It still hangs above the file's first
/// line, which exists for as long as the file does.
fn observe(pin: &PinRef, read_file: &impl Fn(&str) -> Option<String>) -> PinObservation {
    let Some(text) = read_file(&pin.file_path) else {
        return PinObservation {
            stale: true,
            line: None,
        };
    };

    if pin.whole_file {
        return PinObservation {
            stale: text != pin.block,
            line: Some(1),
        };
    }

    let line = find_block(&text, &pin.block, pin.ordinal);
    PinObservation {
        stale: line.is_none(),
        line,
    }
}

/// The 0-based line indices every occurrence of `block` starts at.
fn occurrences(lines: &[&str], block: &str) -> Vec<usize> {
    let wanted: Vec<&str> = block.lines().collect();
    if wanted.is_empty() || lines.len() < wanted.len() {
        return Vec::new();
    }

    (0..=lines.len() - wanted.len())
        .filter(|&i| lines[i..i + wanted.len()] == wanted[..])
        .collect()
}

/// The content pin for the whole of `text`. The block is the file byte for
/// byte, so the comment goes stale on any edit, a final newline or a line
/// ending included.
#[must_use]
pub fn pin_whole_file(text: &str, file_path: &str) -> ContentPin {
    let lines = normalize_endings(text).lines().count();

    ContentPin {
        file_path: file_path.to_string(),
        block: text.to_string(),
        ordinal: 0,
        start_line: 1,
        end_line: u32::try_from(lines).unwrap_or(u32::MAX).max(1),
    }
}

/// The content pin for a line range of `text`, 1-based and inclusive.
///
/// The block is the file's own lines, so it matches itself, and the ordinal is
/// which occurrence of that block this range is. Without the ordinal a thread
/// on the second of two identical blocks would render against the first.
///
/// # Errors
///
/// Returns `invalid_range` when the range is empty or names lines the file does
/// not have.
pub fn pin_range(
    text: &str,
    file_path: &str,
    start_line: u32,
    end_line: u32,
) -> Result<ContentPin, TrunkError> {
    let normalized = normalize_endings(text);
    let lines: Vec<&str> = normalized.lines().collect();
    let (first, last) = (start_line as usize, end_line as usize);
    if first == 0 || first > last || last > lines.len() {
        return Err(TrunkError::new(
            Code::InvalidRange,
            format!("{file_path} has no lines {start_line}..{end_line}"),
        ));
    }

    let block = lines[first - 1..last].join("\n");
    // A selection of nothing but blank lines has no content to find, so the
    // thread would read stale from the moment it was written, on a file nobody
    // touched, and no edit could ever clear it. Refusing at the pin is the only
    // place that can say so; by the time it is a row it is indistinguishable
    // from a block the file has lost.
    if block.trim().is_empty() {
        return Err(TrunkError::new(
            Code::InvalidRange,
            format!("{file_path} lines {start_line}..{end_line} hold nothing to pin"),
        ));
    }
    let ordinal = occurrences(&lines, &block)
        .iter()
        .position(|&start| start == first - 1)
        .and_then(|i| u32::try_from(i).ok())
        .unwrap_or(0);

    Ok(ContentPin {
        file_path: file_path.to_string(),
        block,
        ordinal,
        start_line,
        end_line,
    })
}

/// Whether the block occurs anywhere in the file.
///
/// That is the whole staleness rule, and what the orphan classifier asks too.
/// The ordinal plays no part: keying presence on it would mark a thread stale
/// when an earlier twin is deleted.
#[must_use]
pub fn block_occurs(text: &str, block: &str) -> bool {
    find_block(text, block, 0).is_some()
}

/// CRLF and lone CR both become LF, so a block pinned from one file's bytes
/// matches the same content read back whatever its line endings are.
fn normalize_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn rows(conn: &Connection, repo_path: &Path) -> Result<Vec<StaleRow>, TrunkError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, commit_oid, stale, file_path, pin_block, pin_ordinal,
                    resolved_start_line,
                    EXISTS(SELECT 1 FROM minted_snapshots
                           WHERE repo_path = ?1 AND oid = threads.commit_oid),
                    EXISTS(SELECT 1 FROM legacy_snapshot_candidates
                           WHERE repo_path = ?1 AND oid = threads.commit_oid),
                    whole_file, code_changed
             FROM threads
             WHERE review_id IN (SELECT id FROM reviews WHERE repo_path = ?1)",
        )
        .map_err(sqlite_error)?;
    let rows = stmt
        .query_map([repo_key(repo_path)], |row| {
            let file_path: Option<String> = row.get(3)?;
            let block: Option<String> = row.get(4)?;
            let ordinal: Option<i64> = row.get(5)?;
            let resolved: Option<i64> = row.get(6)?;
            let whole_file: bool = row.get(9)?;
            let provenance = Provenance::of(row.get(7)?, row.get(8)?);

            Ok(StaleRow {
                id: row.get(0)?,
                commit_oid: row.get(1)?,
                provenance,
                pin: block.zip(file_path).map(|(block, file_path)| PinRef {
                    file_path,
                    block,
                    ordinal: ordinal.and_then(|o| u32::try_from(o).ok()).unwrap_or(0),
                    whole_file,
                }),
                was_stale: row.get::<_, i64>(2)? != 0,
                resolved_start_line: resolved.and_then(|r| u32::try_from(r).ok()),
                code_changed: row.get(10)?,
            })
        })
        .map_err(sqlite_error)?;

    rows.collect::<Result<Vec<_>, _>>().map_err(sqlite_error)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod block_tests;
