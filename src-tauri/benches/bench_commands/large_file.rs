//! One TypeScript file of about 3,000 lines, with a line or two changed in it.

use std::fs;

use criterion::measurement::WallTime;
use criterion::{BenchmarkGroup, Criterion};
use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::unstaged_file;

use crate::repos::BenchRepo;

const FILE: &str = "large.ts";

/// Blocks of uniform TypeScript, sized so the file lands near 3,000 lines --
/// comfortably under `MAX_SYNTAX_PARSE_LINES` even for a side that parses
/// the whole file, so every case measures highlighting rather than the cap
/// that skips it.
const LARGE_FILE_BLOCKS: usize = 375;
const EARLY_CHANGED_BLOCK: usize = 1;
const LATE_CHANGED_BLOCK: usize = LARGE_FILE_BLOCKS - 2;

pub(crate) fn diff(c: &mut Criterion) {
    let mut group = c.benchmark_group("diff_ts_large_file");
    group.sample_size(20);

    one_changed_line(&mut group, "early_change", EARLY_CHANGED_BLOCK);
    one_changed_line(&mut group, "late_change", LATE_CHANGED_BLOCK);
    edit_and_save(&mut group, "edit_save_loop", &[LATE_CHANGED_BLOCK]);
    edit_and_save(
        &mut group,
        "edit_save_wide_span",
        &[EARLY_CHANGED_BLOCK, LATE_CHANGED_BLOCK],
    );

    group.finish();
}

/// The full pipeline over a one-line change. How deep the change sits is all that varies:
/// each side parses a bounded window above it, so an early change gets a lookback cut short
/// by the top of the file, and a late one the whole lookback.
fn one_changed_line(group: &mut BenchmarkGroup<'_, WallTime>, id: &str, changed_block: usize) {
    let bench_repo = BenchRepo::committed(FILE, &large_typescript_file(None))
        .edited(FILE, &large_typescript_file(Some(changed_block)));

    group.bench_function(id, |b| {
        b.iter(|| unstaged_file(&bench_repo.open(), FILE, &DiffRequestOptions::default()).unwrap());
    });
}

/// The loop of a user who edits and saves: the working-tree side is rewritten before every
/// read. Changing blocks at both ends of the file puts the lines it needs far apart.
fn edit_and_save(group: &mut BenchmarkGroup<'_, WallTime>, id: &str, changed_blocks: &[usize]) {
    let bench_repo = BenchRepo::committed(FILE, &large_typescript_file(None));
    let file = bench_repo.file(FILE);
    let options = DiffRequestOptions::default();
    let mut nonce = 0usize;

    group.bench_function(id, |b| {
        b.iter(|| {
            nonce += 1;
            fs::write(&file, large_typescript_file_variant(changed_blocks, nonce)).unwrap();
            unstaged_file(&bench_repo.open(), FILE, &options).unwrap()
        });
    });
}

/// The uniform blocks, with `total_line` deciding each block's `total` statement --
/// which is the only line any version of this file varies.
fn large_typescript_file_with(total_line: impl Fn(usize) -> String) -> String {
    let mut lines = vec![
        "import type { FileDiff } from \"../lib/types\";".to_string(),
        String::new(),
    ];

    for block in 0..LARGE_FILE_BLOCKS {
        lines.push(format!(
            "export function computeStat{block}(diffs: FileDiff[]): number {{"
        ));
        lines.push(total_line(block));
        lines.push("    for (const fd of diffs) {".to_string());
        lines.push("        total += fd.hunks.length;".to_string());
        lines.push("    }".to_string());
        lines.push("    return total;".to_string());
        lines.push("}".to_string());
        lines.push(String::new());
    }

    lines.join("\n")
}

/// The large file's two versions, differing only in one line of `changed_block`.
/// `None` yields the committed version.
fn large_typescript_file(changed_block: Option<usize>) -> String {
    large_typescript_file_with(|block| {
        if changed_block == Some(block) {
            format!("    let total = {block} * 2;")
        } else {
            format!("    let total = {block};")
        }
    })
}

/// The same file with any number of changed blocks, and `nonce` in every changed
/// line so two rewrites never produce the same bytes -- which is what gives the
/// working-tree side a fresh content OID on each save.
fn large_typescript_file_variant(changed_blocks: &[usize], nonce: usize) -> String {
    large_typescript_file_with(|block| {
        if changed_blocks.contains(&block) {
            format!("    let total = {block} * 2 + {nonce};")
        } else {
            format!("    let total = {block};")
        }
    })
}
