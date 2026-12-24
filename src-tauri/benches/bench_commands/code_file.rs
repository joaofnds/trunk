//! A TypeScript module with several changed hunks, which costs syntax highlighting and a
//! word-level diff as a real review does.

use criterion::Criterion;
use trunk_git::diff::DiffRequestOptions;
use trunk_lib::file_diff::{enrich_file_diff, unstaged_diff_for_highlighting, unstaged_file};

use crate::repos::BenchRepo;

const FILE: &str = "diff-utils.ts";

/// The whole read: the git2 walk and the enrichment after it.
pub(crate) fn diff(c: &mut Criterion) {
    let bench_repo = edited_module();

    c.bench_function("diff_ts_full_pipeline", |b| {
        b.iter(|| unstaged_file(&bench_repo.open(), FILE, &DiffRequestOptions::default()).unwrap());
    });
}

/// The enrichment alone, over a diff and side contents read before the clock starts.
pub(crate) fn enrich(c: &mut Criterion) {
    let bench_repo = edited_module();
    let (raw, side) =
        unstaged_diff_for_highlighting(&bench_repo.open(), FILE, &DiffRequestOptions::default())
            .unwrap()
            .unwrap();

    c.bench_function("enrich_ts_new_perfile", |b| {
        b.iter(|| {
            let mut file = raw.clone();
            enrich_file_diff(&mut file, &side);
            file
        });
    });
}

fn edited_module() -> BenchRepo {
    BenchRepo::committed(FILE, CODE_BEFORE).edited(FILE, CODE_AFTER)
}

/// The module before the edit, whose diff
/// against `CODE_AFTER` exercises the renamed parameter, widened signature,
/// and added field a real review sees.
const CODE_BEFORE: &str = r#"import { invoke } from "@tauri-apps/api/core";
import type { FileDiff, DiffRequestOptions } from "../lib/types";

export async function loadDiff(path: string, options: DiffRequestOptions): Promise<FileDiff[]> {
    const result = await invoke<FileDiff[]>("diff_unstaged", { path, options });
    return result.filter((fd) => !fd.is_binary);
}

export function formatLineNumber(num: number | null): string {
    if (num === null) return "   ";
    return num.toString().padStart(4, " ");
}

export function isContextLine(origin: string): boolean {
    return origin === "Context";
}

export function getLineClass(origin: string): string {
    switch (origin) {
        case "Add": return "line-add";
        case "Delete": return "line-delete";
        default: return "line-context";
    }
}

export async function stageFile(path: string, filePath: string): Promise<void> {
    await invoke("stage_file", { path, filePath });
}

export async function unstageFile(path: string, filePath: string): Promise<void> {
    await invoke("unstage_file", { path, filePath });
}

export function computeStats(diffs: FileDiff[]): { added: number; removed: number } {
    let added = 0;
    let removed = 0;
    for (const fd of diffs) {
        for (const hunk of fd.hunks) {
            for (const line of hunk.lines) {
                if (line.origin === "Add") added++;
                if (line.origin === "Delete") removed++;
            }
        }
    }
    return { added, removed };
}
"#;

/// The same module after the edit.
const CODE_AFTER: &str = r#"import { invoke } from "@tauri-apps/api/core";
import type { FileDiff, DiffRequestOptions, ViewMode } from "../lib/types";

export async function loadDiff(
    path: string,
    filePath: string,
    options: DiffRequestOptions,
): Promise<FileDiff[]> {
    const result = await invoke<FileDiff[]>("diff_unstaged", { path, filePath, options });
    return result.filter((fd) => !fd.is_binary && fd.hunks.length > 0);
}

export function formatLineNumber(num: number | null, width: number = 4): string {
    if (num === null) return " ".repeat(width);
    return num.toString().padStart(width, " ");
}

export function isContextLine(origin: string): boolean {
    return origin === "Context";
}

export function getLineClass(origin: string, viewMode: ViewMode): string {
    const base = (() => {
        switch (origin) {
            case "Add": return "line-add";
            case "Delete": return "line-delete";
            default: return "line-context";
        }
    })();
    return viewMode === "full" ? `${base} full-file` : base;
}

export async function stageFile(repoPath: string, filePath: string): Promise<void> {
    await invoke("stage_file", { path: repoPath, filePath });
}

export async function unstageFile(repoPath: string, filePath: string): Promise<void> {
    await invoke("unstage_file", { path: repoPath, filePath });
}

export function computeStats(diffs: FileDiff[]): { added: number; removed: number; files: number } {
    let added = 0;
    let removed = 0;
    for (const fd of diffs) {
        for (const hunk of fd.hunks) {
            for (const line of hunk.lines) {
                if (line.origin === "Add") added++;
                if (line.origin === "Delete") removed++;
            }
        }
    }
    return { added, removed, files: diffs.length };
}
"#;
