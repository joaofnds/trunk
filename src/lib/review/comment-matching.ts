import type {
	DiffHunk,
	DiffLine,
	ReviewSnapshots,
	Side,
	Thread,
} from "../command-replies.js";
import type { LineNumbers } from "../diff/diff-rows.js";
import type { ReviewFilter } from "../types.js";
import { threadMatchesFilter } from "./review-filter.js";
import { threadLocation } from "./thread-location.js";

export type DiffKind =
	| "commit"
	| "unstaged"
	| "staged"
	| "conflicted"
	| "current_file";

/**
 * The kinds a DiffPanel actually renders. A conflicted file goes to MergeEditor
 * instead, so it never reaches the panel or anything below it.
 */
export type PanelDiffKind = Exclude<DiffKind, "conflicted">;

export interface ViewDescriptor {
	kind: DiffKind;
	commitOid: string | null;
	snapshots: ReviewSnapshots;
}

export function resolveViewOid(view: ViewDescriptor): string | null {
	if (view.kind === "commit") return view.commitOid;
	if (view.kind === "unstaged") return view.snapshots.working_tree_snapshot;
	if (view.kind === "staged") return view.snapshots.index_snapshot;
	return null;
}

export function commentsForView(
	comments: Thread[],
	view: ViewDescriptor,
	filePath: string,
): Thread[] {
	if (view.kind === "current_file") {
		return comments.filter(
			(c) =>
				c.content_pin?.file_path === filePath && c.resolved_start_line != null,
		);
	}

	const viewOid = resolveViewOid(view);
	if (viewOid === null) return [];

	return comments.filter(
		(c) =>
			c.anchor !== null &&
			c.anchor.commit_oid === viewOid &&
			c.anchor.file_path === filePath,
	);
}

/**
 * The inclusive line range a thread occupies on one side, or null when it does
 * not sit on that side at all.
 *
 * A pinned thread answers for "New" only. A current-file diff gives every line
 * the same number on both sides, so a side-blind range would return the thread
 * twice for one line and hand two rows the same key.
 */
export function rangeOn(
	thread: Thread,
	side: Side,
): { start: number; end: number } | null {
	if (thread.whole_file) return null;

	if (thread.anchor !== null) {
		if (thread.anchor.side !== side) return null;

		return { start: thread.anchor.start_line, end: thread.anchor.end_line };
	}

	// Loose equality on purpose: the wire declares both of these optional as
	// well as nullable, so an absent field arrives as undefined and a strict
	// `!== null` would let it through as a range.
	const pin = thread.content_pin;
	const resolved = thread.resolved_start_line;
	if (side !== "New" || pin == null || resolved == null) return null;

	return { start: resolved, end: resolved + (pin.end_line - pin.start_line) };
}

function addThread<Key>(groups: Map<Key, Thread[]>, key: Key, thread: Thread) {
	const group = groups.get(key);
	if (group) group.push(thread);
	else groups.set(key, [thread]);
}

export function threadsByFile(
	threads: readonly Thread[],
	filter: ReviewFilter,
) {
	const byPath = new Map<string, Thread[]>();
	for (const thread of threads) {
		if (!threadMatchesFilter(thread, filter)) continue;

		const path = threadLocation(thread)?.path;
		if (path !== undefined) addThread(byPath, path, thread);
	}

	return byPath;
}

class ThreadsByLine {
	readonly #lines = {
		Old: new Map<number, Thread[]>(),
		New: new Map<number, Thread[]>(),
	};

	add(side: Side, line: number, thread: Thread) {
		addThread(this.#lines[side], line, thread);
	}

	on(side: Side, line: number | null): Thread[] {
		if (line === null) return [];

		return this.#lines[side].get(line) ?? [];
	}

	across({ oldLine, newLine }: LineNumbers): Thread[] {
		const right = this.on("New", newLine);
		const left = this.on("Old", oldLine);
		if (!right.length) return left;
		if (!left.length) return right;

		return right.concat(left);
	}
}

interface ThreadEnd {
	readonly thread: Thread;
	readonly side: Side;
	readonly end: number;
}

/** Where one file's threads are drawn. */
export interface FileThreads {
	readonly wholeFile: Thread[];
	readonly starts: ThreadsByLine;
	readonly ends: ThreadsByLine;
	/** The threads whose last line no hunk shows, by the hunk they come before. */
	readonly gaps: ReadonlyMap<number, Thread[]>;
}

/** The gutter marks a thread's first line. Its comment row follows the last
 * line of the range, or sits between hunks if that line is outside the diff. */
export function indexFileThreads(
	threads: readonly Thread[],
	hunks: readonly DiffHunk[],
): FileThreads {
	const wholeFile: Thread[] = [];
	const starts = new ThreadsByLine();
	const ends = new ThreadsByLine();
	const anchors: ThreadEnd[] = [];

	for (const thread of threads) {
		if (thread.whole_file) {
			wholeFile.push(thread);
			continue;
		}

		const side = thread.anchor?.side ?? "New";
		const range = rangeOn(thread, side);
		if (!range) continue;

		starts.add(side, range.start, thread);
		ends.add(side, range.end, thread);
		anchors.push({ thread, side, end: range.end });
	}

	return { wholeFile, starts, ends, gaps: threadsBetweenHunks(anchors, hunks) };
}

function threadsBetweenHunks(
	anchors: ThreadEnd[],
	hunks: readonly DiffHunk[],
): Map<number, Thread[]> {
	const gaps = new Map<number, Thread[]>();
	if (!anchors.length) return gaps;

	const unseen = { Old: new Set<number>(), New: new Set<number>() };
	for (const { side, end } of anchors) unseen[side].add(end);

	for (const hunk of hunks) {
		for (const line of hunk.lines) {
			if (line.old_lineno !== null) unseen.Old.delete(line.old_lineno);
			if (line.new_lineno !== null) unseen.New.delete(line.new_lineno);
			if (!unseen.Old.size && !unseen.New.size) return gaps;
		}
	}

	// In end-line order each side can advance independently past hunks that
	// precede the thread or have no lines on that side. Slot k precedes hunk k.
	const next = { Old: 0, New: 0 };
	for (const { thread, side, end } of anchors.sort((a, b) => a.end - b.end)) {
		if (!unseen[side].has(end)) continue;

		while (next[side] < hunks.length) {
			const first = firstNumberOn(hunks[next[side]], side);
			if (first !== null && first > end) break;

			next[side]++;
		}

		addThread(gaps, next[side], thread);
	}

	return gaps;
}

function firstNumberOn(hunk: DiffHunk, side: Side): number | null {
	for (const line of hunk.lines) {
		const lineno = numberOn(line, side);
		if (lineno !== null) return lineno;
	}

	return null;
}

function numberOn(line: DiffLine, side: Side): number | null {
	return side === "Old" ? line.old_lineno : line.new_lineno;
}
