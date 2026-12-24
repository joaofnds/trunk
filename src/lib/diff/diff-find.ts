import {
	type FoundMatches,
	findLiteralMatches,
	type MatchRange,
} from "../literal-pattern.js";
import type { DiffRow } from "./diff-rows.js";

interface DiffLocation {
	readonly row: number;
	readonly side: "inline" | "old" | "new";
}

export type DiffMatch = DiffLocation & MatchRange;

type Collect = (content: string, location: DiffLocation) => void;

export function findDiffMatches(
	rows: readonly DiffRow[],
	query: string,
): FoundMatches<DiffMatch> {
	return findLiteralMatches<DiffLocation>(query, (collect) => {
		for (let row = 0; row < rows.length; row++) {
			const shown = rows[row];
			if (shown.kind === "line") collectLine(shown, row, collect);
			else if (shown.kind === "pair") collectPair(shown, row, collect);
		}
	});
}

function collectLine(
	{ line }: Extract<DiffRow, { kind: "line" }>,
	row: number,
	collect: Collect,
): void {
	if (line.origin === "NoNewline") return;

	collect(line.content, { row, side: "inline" });
}

/** Both halves of an unchanged row show the same text, so it is read once. */
function collectPair(
	{ row: { left, right } }: Extract<DiffRow, { kind: "pair" }>,
	row: number,
	collect: Collect,
): void {
	if (left) collect(left.line.content, { row, side: "old" });
	if (right && right.line.origin !== "Context") {
		collect(right.line.content, { row, side: "new" });
	}
}
