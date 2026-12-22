use std::fmt::Write as FmtWrite;

use super::tokens::{TagClass, Token, classify_tag, tag_name, tokenize};
use crate::asset;

/// Size caps above which the word merge falls back to the block-level pair instead
/// of diffing. Mirrors the Source word-diff guards (`diff.rs`: 500-char lines, 40
/// pairs) in spirit — an unguarded `similar` word-diff on a large rewrite was a
/// measured cost, and the working-tree path re-runs on every save.
const MAX_MERGE_BYTES: usize = 20_000;

const MAX_MERGE_TOKENS: usize = 2_000;

/// A diffable unit of an HTML fragment: a run of content (`text`) tagged with the
/// stack of inline elements open around it (`context`). Folding inline tags into
/// context is what lets the diff notice a formatting-only change — the same word
/// under a different context is a different unit — and lets emission reconstruct a
/// balanced wrapper around any del/ins run.
///
/// `key` is the unit's rev-independent identity and is what the diff compares;
/// `text` is what emission writes out. They differ only for an asset URL, whose
/// `rev` query param names the side it was rendered for: the same unchanged image
/// renders as two different `<img>` tags across a Head/working-tree pair, and
/// comparing the raw tag marks it deleted-and-re-added. This is the
/// same rule anchor matching follows when it compares `Block.source` and never
/// `html`. Equality, hashing and ordering skip `text` for this reason — two units
/// that differ only by rev are the same unit.
#[derive(Debug, Clone, Eq)]
struct Unit {
    context: Vec<String>,
    text: String,
    key: String,
}

impl Unit {
    fn new(context: Vec<String>, text: String) -> Self {
        let key = strip_asset_rev(&text);
        Self { context, text, key }
    }

    /// The fields that define identity, in the order `Ord` compares them.
    fn identity(&self) -> (&[String], &str) {
        (&self.context, &self.key)
    }
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl std::hash::Hash for Unit {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.identity().hash(state);
    }
}

impl PartialOrd for Unit {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Unit {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.identity().cmp(&other.identity())
    }
}

/// Blank the `rev` value, and the directory half of the `path` value, of every
/// `trunk-asset://` URL in a fragment, so the two sides of a diff compare an
/// image by what it points at rather than by which revision rendered it or
/// which directory the document sat in.
///
/// The directory goes because a renamed file resolves its relative images
/// against the path it had at each rev, so a document moved between
/// directories renders one untouched image as two different URLs. Only the
/// segments before the last `%2F` are dropped: two genuinely different images
/// still differ by their file name, which is the invariant
/// `strip_asset_rev_blanks_only_the_rev_and_leaves_other_text` pins.
///
/// The match is anchored on the whole prefix `build_image_rewrite` emits, up to
/// and including `rev=`, because `rev=` on its own is ordinary prose in a Git
/// tool's documentation (`--rev=main`, `prev=`). Matching it loose made a real
/// edit compare equal and put an unmarked row on screen — the defect class the
/// asset rewrite itself was working around.
pub(super) fn strip_asset_rev(text: &str) -> String {
    /// Where a URL stops: the attribute quote, the tag end, or whitespace. A
    /// query param separator does not end the URL, only the value before it.
    fn url_end(s: &str) -> usize {
        s.find(|c: char| c == '"' || c == '\'' || c == '>' || c.is_whitespace())
            .unwrap_or(s.len())
    }

    /// Rewrite one param's value in place, keeping the tail `keep` returns.
    /// `&` is `&amp;` once the URL is an HTML attribute, so accept both.
    fn rewrite_param(url: &str, name: &str, keep: impl Fn(&str) -> usize) -> Option<String> {
        for sep in [format!("&amp;{name}="), format!("&{name}=")] {
            let Some(at) = url.find(&sep) else {
                continue;
            };
            let value_at = at + sep.len();
            let value_len = url[value_at..].find('&').unwrap_or(url.len() - value_at);
            let value = &url[value_at..value_at + value_len];

            return Some(format!(
                "{}{}{}",
                &url[..value_at],
                &value[keep(value)..],
                &url[value_at + value_len..]
            ));
        }
        None
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(asset::URL_START) {
        out.push_str(&rest[..at]);
        let url = &rest[at..at + url_end(&rest[at..])];
        rest = &rest[at + url.len()..];

        let blanked = rewrite_param(url, "rev", str::len);
        let url = blanked.as_deref().unwrap_or(url);
        // The path's directory is everything up to the last encoded separator.
        let named = rewrite_param(url, "path", |value| {
            value.rfind("%2F").map_or(0, |slash| slash + "%2F".len())
        });

        out.push_str(named.as_deref().unwrap_or(url));
    }
    out.push_str(rest);
    out
}

/// Fold a token stream into content units, resolving inline tags into each unit's
/// open-element context. `None` if the fragment's inline tags don't nest (a close
/// with no matching open, or an unclosed open) — a malformed fragment the merge
/// refuses rather than trying to balance.
fn build_units(tokens: &[Token]) -> Option<Vec<Unit>> {
    let mut stack: Vec<String> = Vec::new();
    let mut units = Vec::new();
    for token in tokens {
        match token {
            Token::Word(text) | Token::Space(text) => {
                units.push(Unit::new(stack.clone(), text.clone()));
            }
            Token::Tag(tag) => match classify_tag(tag) {
                TagClass::InlineOpen => stack.push(tag.clone()),
                TagClass::InlineClose => match stack.last() {
                    Some(top) if tag_name(top) == tag_name(tag) => {
                        stack.pop();
                    }
                    _ => return None,
                },
                TagClass::Passthrough => units.push(Unit::new(stack.clone(), tag.clone())),
            },
        }
    }
    stack.is_empty().then_some(units)
}

/// Open/close inline tags in `current` so it matches `target`, appending the tags
/// to `out`. Shared prefix stays; the divergent tail is closed (deepest first) then
/// the target's tail is opened.
fn transition(out: &mut String, current: &mut Vec<String>, target: &[String]) {
    let common = current
        .iter()
        .zip(target.iter())
        .take_while(|(a, b)| a == b)
        .count();
    while current.len() > common {
        let tag = current.pop().expect("len > common ≥ 0");
        let _ = write!(out, "</{}>", tag_name(&tag));
    }
    for tag in &target[common..] {
        out.push_str(tag);
        current.push(tag.clone());
    }
}

/// Emit one del/ins run: close every open inline element first (so the wrapper can
/// never straddle an element boundary), then wrap the run — reconstructing each
/// unit's own context inside the wrapper so a struck `<code>`/`<strong>` keeps its
/// tags and the fragment stays balanced.
/// A changed run of nothing but whitespace is reflow, not content. Marking it
/// paints a blank sliver on the screen; the caller emits it unmarked instead.
fn run_is_whitespace(units: &[Unit]) -> bool {
    units.iter().all(|u| u.text.trim().is_empty())
}

/// Returns whether it wrote a mark. A run of pure whitespace passes through
/// unwrapped, so it marks nothing; callers use this to tell a merge that showed
/// the reader a change from one that silently showed the same words again.
/// Asking the output string whether it contains the class name cannot answer
/// that: a document is free to contain `md-word-delete` as literal prose.
fn emit_run(
    out: &mut String,
    open: &mut Vec<String>,
    units: &[Unit],
    tag: &str,
    class: &str,
) -> bool {
    if run_is_whitespace(units) {
        for unit in units {
            transition(out, open, &unit.context);
            out.push_str(&unit.text);
        }
        return false;
    }

    transition(out, open, &[]);
    let _ = write!(out, "<{tag} class=\"{class}\">");
    let mut local: Vec<String> = Vec::new();
    for unit in units {
        transition(out, &mut local, &unit.context);
        out.push_str(&unit.text);
    }
    transition(out, &mut local, &[]);
    let _ = write!(out, "</{tag}>");
    true
}

/// The unit diff regrouped for emission. A `Changed` run carries every unit of
/// a contiguous rewritten region, both sides, including the whitespace-only
/// equal runs between its change ops: the spaces between rewritten words
/// survive an edit, and diffing past them one op at a time shattered one
/// rewrite into single-word del/ins pairs jammed back to back.
enum MergeRun {
    Equal {
        old_index: usize,
        new_index: usize,
        len: usize,
    },
    Changed {
        before: Vec<Unit>,
        after: Vec<Unit>,
    },
}

/// Regroup the unit diff's ops into `MergeRun`s, coalescing change ops across
/// the whitespace-only equal runs that separate them. An equal run bridges
/// only when a change op follows it; a trailing space after the last change
/// stays equal.
fn coalesce_runs(ops: &[similar::DiffOp], before: &[Unit], after: &[Unit]) -> Vec<MergeRun> {
    let mut runs: Vec<MergeRun> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let old = op.old_range();
        let new = op.new_range();
        if !matches!(op, similar::DiffOp::Equal { .. }) {
            push_changed(&mut runs, &before[old], &after[new]);
            continue;
        }

        let bridges = matches!(runs.last(), Some(MergeRun::Changed { .. }))
            && ops
                .get(i + 1)
                .is_some_and(|next| !matches!(next, similar::DiffOp::Equal { .. }))
            && run_is_whitespace(&after[new.clone()]);
        if bridges {
            push_changed(&mut runs, &before[old], &after[new]);
        } else {
            runs.push(MergeRun::Equal {
                old_index: old.start,
                new_index: new.start,
                len: new.len(),
            });
        }
    }
    runs
}

fn push_changed(runs: &mut Vec<MergeRun>, before: &[Unit], after: &[Unit]) {
    match runs.last_mut() {
        Some(MergeRun::Changed {
            before: del,
            after: ins,
        }) => {
            del.extend_from_slice(before);
            ins.extend_from_slice(after);
        }
        _ => runs.push(MergeRun::Changed {
            before: before.to_vec(),
            after: after.to_vec(),
        }),
    }
}

/// Whether `units` leaves emission inside a `<pre>` block. `pre` is not an
/// inline element, so its tags ride through as passthrough content units and
/// the open-context stack never sees them.
fn track_preformatted(units: &[Unit], preformatted: &mut bool) {
    for unit in units {
        if unit.text.starts_with('<') && tag_name(&unit.text) == "pre" {
            *preformatted = !unit.text.starts_with("</");
        }
    }
}

/// Walk the regrouped diff into one merged fragment: `Equal` runs pass through
/// (adjusting the open-context), each `Changed` run becomes one balanced
/// `md-word-delete` wrapper and one `md-word-add` wrapper, separated by a
/// space so struck text never renders jammed against inserted text. Inside
/// `<pre>` no space is fabricated: whitespace is preserved there, and the
/// separator would corrupt the displayed code.
/// The flag reports whether any mark was written, so a caller can refuse a merge
/// that shows the reader nothing without having to search the output for a class
/// name the document itself might contain.
fn merge_emit(runs: &[MergeRun], after: &[Unit]) -> (String, bool) {
    let mut out = String::new();
    let mut open: Vec<String> = Vec::new();
    let mut preformatted = false;
    let mut marked = false;
    for run in runs {
        match run {
            MergeRun::Equal { new_index, len, .. } => {
                let units = &after[*new_index..new_index + len];
                for unit in units {
                    transition(&mut out, &mut open, &unit.context);
                    out.push_str(&unit.text);
                }
                track_preformatted(units, &mut preformatted);
            }
            MergeRun::Changed { before, after } => {
                marked |= emit_run(&mut out, &mut open, before, "del", "md-word-delete");
                track_preformatted(before, &mut preformatted);
                if !preformatted && !run_is_whitespace(before) && !run_is_whitespace(after) {
                    out.push(' ');
                }
                marked |= emit_run(&mut out, &mut open, after, "ins", "md-word-add");
                track_preformatted(after, &mut preformatted);
            }
        }
    }
    transition(&mut out, &mut open, &[]);
    (out, marked)
}

/// Self-check that the merged fragment's tags nest correctly. The merge returns
/// `None` rather than hand a caller broken markup — losing a real change to the
/// block-level fallback beats emitting an unbalanced fragment.
pub(super) fn merged_is_balanced(html: &str) -> bool {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        let Some(close) = rest.find('>') else {
            return false;
        };
        let tag = &rest[..=close];
        rest = &rest[close + 1..];
        match classify_tag(tag) {
            TagClass::InlineOpen => stack.push(tag_name(tag)),
            TagClass::InlineClose => match stack.pop() {
                Some(name) if name == tag_name(tag) => {}
                _ => return false,
            },
            TagClass::Passthrough => {}
        }
    }
    stack.is_empty()
}

/// Fraction of *word* tokens that must change before the merge gives up and falls
/// back — the "confetti" fence. Measured on words only (not tags/whitespace) so a
/// formatting-only move (e.g. un-bolding a word) leaves every word Equal and stays
/// cheap, while a genuine rewrite pushes it over the threshold.
///
/// A fraction rather than a float so the comparison is exact integer
/// arithmetic: the counters it weighs are word counts.
const MAX_CHANGED_SHARE: (usize, usize) = (1, 2);

/// Count the `Word` tokens in a slice. Density is measured on words only: the
/// always-shared structural tokens (`<p>`/`</p>` tags, aligned whitespace) would
/// otherwise dilute the ratio so far that no all-word rewrite could ever cross the
/// threshold at the block level (a `<p>`-wrapped fragment is ~half tags+spaces).
fn word_count(tokens: &[Token]) -> usize {
    tokens
        .iter()
        .filter(|t| matches!(t, Token::Word(_)))
        .count()
}

/// Whether more than `MAX_CHANGED_SHARE` of the word tokens change — the signal
/// that this is a rewrite, not an edit, and a word-level diff would be noise
/// (grill §"Sharpened the guards"): the dedicated density fence.
fn too_dense(before: &[Token], after: &[Token]) -> bool {
    let total = word_count(before) + word_count(after);
    if total == 0 {
        return false;
    }
    let mut changed = 0usize;
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, before, after) {
        match op {
            similar::DiffOp::Equal { .. } => {}
            similar::DiffOp::Delete {
                old_index, old_len, ..
            } => changed += word_count(&before[old_index..old_index + old_len]),
            similar::DiffOp::Insert {
                new_index, new_len, ..
            } => changed += word_count(&after[new_index..new_index + new_len]),
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                changed += word_count(&before[old_index..old_index + old_len]);
                changed += word_count(&after[new_index..new_index + new_len]);
            }
        }
    }
    // changed / total > num / den, cross-multiplied so nothing rounds.
    let (num, den) = MAX_CHANGED_SHARE;
    changed * den > total * num
}

/// Merge the raw (unsanitized) before/after HTML of one changed leaf block into a
/// single word-level diff fragment: removed words wrapped in
/// `<del class="md-word-delete">`, added in `<ins class="md-word-add">`, tags kept
/// balanced. `None` when a guard trips (input imbalance, an unbalanced result, or
/// a merge that marked nothing) — the caller then falls back to the shipped
/// block-level `Removed`+`Added` pair.
/// The output is `UNsanitized`; `changed_fragments` sanitizes it before it crosses IPC.
pub(super) fn html_token_merge(before_raw: &str, after_raw: &str) -> Option<String> {
    let (_, after_units, runs) = merge_units(before_raw, after_raw)?;
    let (merged, marked) = merge_emit(&runs, &after_units);
    if !marked {
        // Nothing visible changed between the two renders, so a single merged
        // copy would state a change it cannot show. The before/after pair at
        // least gives the reader two copies to compare. `leaf_word_merge`
        // refuses the same shape for the same reason.
        return None;
    }
    merged_is_balanced(&merged).then_some(merged)
}

/// The guarded front half every word merge shares: size, token, and density
/// fences, then units, their diff, and the coalesced runs. `None` means the
/// pair is not merge material and the caller falls back to its block- or
/// leaf-level rendering.
type MergeUnits = (Vec<Unit>, Vec<Unit>, Vec<MergeRun>);

fn merge_units(before_raw: &str, after_raw: &str) -> Option<MergeUnits> {
    if before_raw.len() > MAX_MERGE_BYTES || after_raw.len() > MAX_MERGE_BYTES {
        return None;
    }
    let before_tokens = tokenize(before_raw);
    let after_tokens = tokenize(after_raw);
    if before_tokens.len() > MAX_MERGE_TOKENS || after_tokens.len() > MAX_MERGE_TOKENS {
        return None;
    }
    if too_dense(&before_tokens, &after_tokens) {
        return None;
    }
    let before_units = build_units(&before_tokens)?;
    let after_units = build_units(&after_tokens)?;
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, &before_units, &after_units);
    let runs = coalesce_runs(&ops, &before_units, &after_units);
    Some((before_units, after_units, runs))
}

/// Which copy of a `Changed` row a side-specific merge feeds.
#[derive(Clone, Copy, PartialEq)]
enum MergeSide {
    Before,
    After,
}

/// One copy's view of the word merge: `Equal` runs pass through from this
/// side's units, this side's changed runs are marked (`del` on the before
/// copy, `ins` on the after), and the other side's runs are omitted — the
/// before copy shows what left, the after copy what arrived.
fn merge_emit_one_side(
    runs: &[MergeRun],
    before: &[Unit],
    after: &[Unit],
    side: MergeSide,
) -> (String, bool) {
    let mut out = String::new();
    let mut open: Vec<String> = Vec::new();
    let mut marked = false;
    for run in runs {
        match run {
            MergeRun::Equal {
                old_index,
                new_index,
                len,
            } => {
                let units = match side {
                    MergeSide::Before => &before[*old_index..old_index + len],
                    MergeSide::After => &after[*new_index..new_index + len],
                };
                for unit in units {
                    transition(&mut out, &mut open, &unit.context);
                    out.push_str(&unit.text);
                }
            }
            MergeRun::Changed { before, after } => {
                marked |= match side {
                    MergeSide::Before => {
                        emit_run(&mut out, &mut open, before, "del", "md-word-delete")
                    }
                    MergeSide::After => emit_run(&mut out, &mut open, after, "ins", "md-word-add"),
                };
            }
        }
    }
    transition(&mut out, &mut open, &[]);
    (out, marked)
}

/// Word-merge one pair of container leaves into the two side-specific marked
/// fragments, both balance-checked. `None` sends the pair back to the
/// whole-leaf tint.
pub(super) fn leaf_word_merge(before_raw: &str, after_raw: &str) -> Option<(String, String)> {
    let (before_units, after_units, runs) = merge_units(before_raw, after_raw)?;
    let (before_marked, before_has_mark) =
        merge_emit_one_side(&runs, &before_units, &after_units, MergeSide::Before);
    let (after_marked, after_has_mark) =
        merge_emit_one_side(&runs, &before_units, &after_units, MergeSide::After);
    if !before_has_mark && !after_has_mark {
        // Nothing visible changed between the renders (a markup-only edit the
        // renderer omits); unmarked copies would hide the change entirely,
        // the tint at least says where it is.
        return None;
    }
    (merged_is_balanced(&before_marked) && merged_is_balanced(&after_marked))
        .then_some((before_marked, after_marked))
}
