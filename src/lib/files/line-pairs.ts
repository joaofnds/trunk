import type { DiffLine } from "../command-replies.js";
import { itemAt } from "../item-at.js";

interface Seat {
	readonly line: DiffLine;
	readonly lineIndex: number;
}

export interface PairedRow {
	readonly left: Seat | null;
	readonly right: Seat | null;
}

interface ChangeRun {
	readonly deletes: readonly Seat[];
	readonly adds: readonly Seat[];
	readonly end: number;
}

export function pairLines(lines: readonly DiffLine[]): PairedRow[] {
	const rows: PairedRow[] = [];

	let at = 0;
	while (at < lines.length) {
		const line = itemAt(lines, at);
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

/** Current partners are Incoming offsets within this run. */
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

function changeAt(lines: readonly DiffLine[], start: number): ChangeRun {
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

function runOf(
	lines: readonly DiffLine[],
	start: number,
	origin: DiffLine["origin"],
): Seat[] {
	const run: Seat[] = [];
	for (let lineIndex = start; lineIndex < lines.length; lineIndex++) {
		const line = itemAt(lines, lineIndex);
		if (line.origin !== origin) break;

		run.push({ line, lineIndex });
	}

	return run;
}

function pairChange(change: ChangeRun): PairedRow[] {
	const { deletes, adds } = change;
	const refined = [...deletes, ...adds].some(
		({ line }) => line.pairing.kind !== "unknown",
	);
	const pairs = refined
		? pairedIndices(partnersOf(change), adds.length)
		: Array.from(
				{ length: Math.max(deletes.length, adds.length) },
				(_, i) => [i, i] as const,
			);

	return Array.from(pairs, ([left, right]) => ({
		left: deletes[left] ?? null,
		right: adds[right] ?? null,
	}));
}

function partnersOf({ deletes, adds }: ChangeRun): (number | null)[] {
	return deletes.map(({ line }) =>
		line.pairing.kind === "partner"
			? line.pairing.line - itemAt(adds, 0).lineIndex
			: null,
	);
}
