import type { PairedRow } from "../files/line-pairs.js";
import { inlineSide } from "../files/shown-file.js";
import type { ShownLine } from "../history/blame-column.svelte.js";
import type { DiffRow } from "./diff-rows.js";

export function inlineShownLines(
	rows: readonly DiffRow[],
	path: string,
): (ShownLine | null)[] {
	return rows.map((row) =>
		row.kind === "line" && row.path === path
			? { line: row.line, side: inlineSide(row.line) }
			: null,
	);
}

export interface SplitShownLines {
	readonly unchanged: readonly (ShownLine | null)[];
	readonly old: readonly (ShownLine | null)[];
	readonly new: readonly (ShownLine | null)[];
}

export function splitShownLines(
	rows: readonly DiffRow[],
	path: string,
): SplitShownLines {
	const pairs = rows.map((row) =>
		row.kind === "pair" && row.path === path ? shownPair(row.row) : NO_PAIR,
	);

	return {
		unchanged: pairs.map((pair) => pair.unchanged),
		old: pairs.map((pair) => pair.old),
		new: pairs.map((pair) => pair.new),
	};
}

interface ShownPair {
	readonly unchanged: ShownLine | null;
	readonly old: ShownLine | null;
	readonly new: ShownLine | null;
}

const NO_PAIR: ShownPair = { unchanged: null, old: null, new: null };

function shownPair({ left, right }: PairedRow): ShownPair {
	const before: ShownLine | null = left && { line: left.line, side: "old" };
	const after: ShownLine | null = right && { line: right.line, side: "new" };

	return right?.line.origin === "Context"
		? { ...NO_PAIR, unchanged: after }
		: { ...NO_PAIR, old: before, new: after };
}
