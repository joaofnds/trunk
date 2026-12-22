import type { DiffHunk, DiffLine, FileDiff } from "./command-replies.js";
import { reportErrorToast } from "./error-report.js";

const PAGE = 20;

// A zero-length range names the line *before* the insertion point.
function start(hunk: DiffHunk) {
	return hunk.new_start + Number(hunk.new_lines === 0);
}

function gapAbove(file: FileDiff, index: number) {
	const previous = file.hunks[index - 1];
	const end = previous ? start(previous) + previous.new_lines : 1;

	return Math.max(0, start(file.hunks[index]) - end);
}

// A working tree can change while its full diff is in flight. Match both
// coordinates and the text even when Git has no new blob id to compare.
function gapsOf(file: FileDiff, full: FileDiff) {
	if (
		full.path !== file.path ||
		full.old_id !== file.old_id ||
		full.new_id !== file.new_id
	)
		return null;

	const lines = full.hunks.flatMap((hunk) => hunk.lines);
	const gaps: DiffLine[][] = [];
	let cursor = 0;
	for (const hunk of file.hunks) {
		// Even a full diff may skip the middle of a very large gap. Only
		// the contiguous context immediately above this hunk can be shown.
		const boundary = start(hunk);
		let begin = cursor;
		for (; cursor < lines.length; cursor++) {
			const line = lines[cursor];
			if (
				line.origin !== "Context" ||
				line.old_lineno === null ||
				line.new_lineno === null ||
				line.new_lineno >= boundary
			)
				break;
			if (
				cursor > begin &&
				lines[cursor - 1].new_lineno !== line.new_lineno - 1
			)
				begin = cursor;
		}

		if (cursor > begin && lines[cursor - 1].new_lineno !== boundary - 1)
			return null;
		gaps.push(lines.slice(begin, cursor));
		for (const line of hunk.lines) {
			const other = lines[cursor++];
			if (
				!other ||
				line.origin !== other.origin ||
				line.old_lineno !== other.old_lineno ||
				line.new_lineno !== other.new_lineno ||
				line.content !== other.content
			)
				return null;
		}
	}
	for (; cursor < lines.length; cursor++) {
		const { origin } = lines[cursor];
		if (origin === "Add" || origin === "Delete") return null;
	}
	return gaps;
}

function prepend(hunk: DiffHunk, lines: DiffLine[]): DiffHunk {
	const first = lines[0];
	if (!first) return hunk;

	const shifted = hunk.lines.map((line) =>
		line.pairing.kind === "partner"
			? {
					...line,
					pairing: { ...line.pairing, line: line.pairing.line + lines.length },
				}
			: line,
	);

	const oldStart = first.old_lineno ?? hunk.old_start;
	const newStart = first.new_lineno ?? hunk.new_start;
	const oldLines = hunk.old_lines + lines.length;
	const newLines = hunk.new_lines + lines.length;
	// Git's function hint belongs to the original start, which can now
	// be inside the visible context.
	return {
		...hunk,
		header: `@@ -${oldStart},${oldLines} +${newStart},${newLines} @@`,
		old_start: oldStart,
		new_start: newStart,
		old_lines: oldLines,
		new_lines: newLines,
		lines: [...lines, ...shifted],
	};
}

export class HunkContext {
	#shown = $state.raw<number[]>([]);
	#gaps: DiffLine[][] | null = null;
	#reading = $state<number | null>(null);

	constructor(
		readonly file: FileDiff,
		private readonly read: (path: string) => Promise<FileDiff | null>,
		private readonly shiftSelection: (index: number, by: number) => void,
	) {}

	get expanded(): FileDiff {
		if (!this.#shown.some(Boolean)) return this.file;

		return {
			...this.file,
			hunks: this.file.hunks.map((hunk, index) => {
				const count = this.offset(index);
				const gap = this.#gaps?.[index];
				return gap && count ? prepend(hunk, gap.slice(-count)) : hunk;
			}),
		};
	}

	offset(index: number) {
		return this.#shown[index] ?? 0;
	}

	controls(index: number) {
		const shown = this.offset(index);
		const remaining =
			(this.#gaps?.[index].length ?? gapAbove(this.file, index)) - shown;

		return {
			more: Math.min(PAGE, remaining),
			shown,
			busy: this.#reading === index,
			disabled: this.#reading !== null,
		};
	}

	async reveal(index: number) {
		const { more, shown, disabled } = this.controls(index);
		if (!more || disabled) return;

		if (!this.#gaps) {
			this.#reading = index;
			try {
				const full = await this.read(this.file.path);
				if (!full) return;

				this.#gaps = gapsOf(this.file, full);
				if (!this.#gaps)
					throw new Error(
						"The file no longer matches this diff. Reload it to show context.",
					);
			} catch (error) {
				reportErrorToast(error, "Could not load unchanged lines");
				return;
			} finally {
				this.#reading = null;
			}
		}

		this.#set(index, Math.min(shown + more, this.#gaps[index].length));
	}

	collapse(index: number) {
		this.#set(index, 0);
	}

	#set(index: number, count: number) {
		const next = [...this.#shown];
		next[index] = count;
		this.shiftSelection(index, count - this.offset(index));
		this.#shown = next;
	}
}
