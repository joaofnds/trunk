import type { DiffLine } from "../command-replies.js";

/** A line of the diff in one half of a row, with the index it has in its hunk. */
interface Seat {
	readonly line: DiffLine;
	readonly lineIndex: number;
}

/** A row of the split layout: a line of the old side beside one of the new,
 *  `null` where a side has no line to show against the other's. */
export interface PairedRow {
	readonly left: Seat | null;
	readonly right: Seat | null;
}

/** The lines a change removes and the lines it adds in their place. */
interface Change {
	readonly deletes: readonly Seat[];
	readonly adds: readonly Seat[];
	/** The index of the line after the change. */
	readonly end: number;
}

/** A hunk's lines as the split layout's rows. A context line sits on both
 *  sides, and a change sets what it removes beside what it adds. */
export function pairLines(lines: readonly DiffLine[]): PairedRow[] {
	const rows: PairedRow[] = [];

	let at = 0;
	while (at < lines.length) {
		const line = lines[at];
		switch (line.origin) {
			case "Context": {
				const seat = { line, lineIndex: at };
				rows.push({ left: seat, right: seat });
				at++;
				break;
			}
			// Git's no-newline marker annotates the line above it rather than being
			// a line of either side, so it takes no row.
			case "NoNewline":
				at++;
				break;
			case "Delete":
			case "Add": {
				const change = changeAt(lines, at);
				for (const row of pairChange(change)) rows.push(row);
				at = change.end;
				break;
			}
			default:
				throw new Error(`Unknown diff origin ${line.origin satisfies never}`);
		}
	}

	return rows;
}

/** Seat one refined run in source order. Unmatched lines get a blank opposite
 *  cell; Current partners are Incoming offsets within this run. */
export function* pairedIndices(
	partners: readonly (number | null)[],
	incomingCount: number,
): Generator<[number, number]> {
	let incoming = 0;
	for (const [current, partner] of partners.entries()) {
		if (partner === null) {
			yield [current, -1];
			continue;
		}
		while (incoming < partner) yield [-1, incoming++];
		yield [current, incoming++];
	}
	while (incoming < incomingCount) yield [-1, incoming++];
}

function changeAt(lines: readonly DiffLine[], start: number): Change {
	const deletes = runOf(lines, start, "Delete");

	// The marker between a replacement's two halves does not end the change, or
	// the lines added would lose the ones they replace.
	let addsStart = start + deletes.length;
	if (deletes.length > 0 && lines[addsStart]?.origin === "NoNewline") {
		addsStart++;
	}
	const adds = runOf(lines, addsStart, "Add");

	return { deletes, adds, end: addsStart + adds.length };
}

/** The lines of one origin that follow each other from `start`. */
function runOf(
	lines: readonly DiffLine[],
	start: number,
	origin: DiffLine["origin"],
): Seat[] {
	const run: Seat[] = [];
	for (let i = start; lines[i]?.origin === origin; i++) {
		run.push({ line: lines[i], lineIndex: i });
	}

	return run;
}

/** The rows of a change: each line beside the partner the word diff gave it,
 *  or in order where the word diff did not read the change. */
function pairChange({ deletes, adds }: Change): PairedRow[] {
	const refined = [...deletes, ...adds].some(
		({ line }) => line.pairing.kind !== "unknown",
	);
	const pairs = refined
		? pairedIndices(partnersOf(deletes, adds), adds.length)
		: Array.from(
				{ length: Math.max(deletes.length, adds.length) },
				(_, i) => [i, i] as const,
			);

	return Array.from(pairs, ([left, right]) => ({
		left: deletes[left] ?? null,
		right: adds[right] ?? null,
	}));
}

/** The place among `adds` of each removed line's partner. */
function partnersOf(
	deletes: readonly Seat[],
	adds: readonly Seat[],
): (number | null)[] {
	return deletes.map(({ line }) =>
		line.pairing.kind === "partner"
			? line.pairing.line - adds[0].lineIndex
			: null,
	);
}
