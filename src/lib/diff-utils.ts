import type { DiffLine, DiffOrigin, Side } from "./command-replies.js";
import type { PanelDiffKind } from "./comment-matching.js";

/**
 * Represents a paired row for split (side-by-side) diff display.
 * Context lines appear on both sides. Delete lines go to the left, Add lines to the right.
 * When one side has more lines, null entries (phantom rows) pad the shorter side.
 * Each entry carries the original lineIndex for correct staging callbacks.
 */
export interface PairedRow {
	left: { line: DiffLine; lineIndex: number } | null;
	right: { line: DiffLine; lineIndex: number } | null;
}

/**
 * Transforms a flat array of DiffLines into paired rows for split (side-by-side) display.
 * Context lines appear on both sides. Delete lines go to the left, Add lines to the right.
 * When one side has more lines, null entries (phantom rows) pad the shorter side.
 * Each entry carries the original lineIndex for correct staging callbacks.
 */
export function pairLines(lines: DiffLine[]): PairedRow[] {
	const rows: PairedRow[] = [];
	let i = 0;

	while (i < lines.length) {
		const line = lines[i];

		if (line.origin === "Context") {
			rows.push({
				left: { line, lineIndex: i },
				right: { line, lineIndex: i },
			});
			i++;
			continue;
		}

		// git's no-newline marker annotates the line above it rather than being a
		// line of either side, so it occupies no row on either half.
		if (line.origin === "NoNewline") {
			i++;
			continue;
		}

		// Neither run below would advance the cursor on an unknown wire value.
		if (line.origin !== "Add" && line.origin !== "Delete") {
			throw new Error(`Unknown diff origin ${line.origin satisfies never}`);
		}

		// Collect consecutive deletes
		const deletes: { line: DiffLine; lineIndex: number }[] = [];
		while (i < lines.length && lines[i].origin === "Delete") {
			deletes.push({ line: lines[i], lineIndex: i });
			i++;
		}

		// The marker between a replacement's two halves must not end the delete
		// run: stepping over it keeps the adds paired with the deletes they
		// replace, which is the single row git itself shows.
		if (
			deletes.length > 0 &&
			i < lines.length &&
			lines[i].origin === "NoNewline"
		) {
			i++;
		}

		// Collect consecutive adds
		const adds: { line: DiffLine; lineIndex: number }[] = [];
		while (i < lines.length && lines[i].origin === "Add") {
			adds.push({ line: lines[i], lineIndex: i });
			i++;
		}

		if (blockHasPairingInfo(deletes, adds)) {
			pairByPartner(deletes, adds, rows);
			continue;
		}

		// No word-diff verdict for this block: pair positionally, phantom
		// rows fill the shorter side.
		const maxLen = Math.max(deletes.length, adds.length);
		for (let j = 0; j < maxLen; j++) {
			rows.push({
				left: j < deletes.length ? deletes[j] : null,
				right: j < adds.length ? adds[j] : null,
			});
		}
	}

	return rows;
}

type Seat = { line: DiffLine; lineIndex: number };

function blockHasPairingInfo(deletes: Seat[], adds: Seat[]): boolean {
	return [...deletes, ...adds].some(
		(seat) => seat.line.pairing.kind !== "unknown",
	);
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

function pairByPartner(deletes: Seat[], adds: Seat[], rows: PairedRow[]): void {
	const partners = deletes.map(({ line }) =>
		line.pairing.kind === "partner"
			? line.pairing.line - adds[0].lineIndex
			: null,
	);
	for (const [left, right] of pairedIndices(partners, adds.length)) {
		rows.push({ left: deletes[left] ?? null, right: adds[right] ?? null });
	}
}

/** What a screen reader calls the control in a selectable line's gutter. The
 *  numbers it shows cannot name it: a hunk shows the same number on a removed
 *  line and on the added line that replaced it. */
export function gripLabel(line: DiffLine): string {
	if (line.origin === "Add") return `Select added line ${line.new_lineno}`;
	if (line.origin === "Delete") return `Select removed line ${line.old_lineno}`;
	return `Select line ${line.new_lineno}`;
}

export function isChange(line: DiffLine): boolean {
	return line.origin === "Add" || line.origin === "Delete";
}

/** Git's newline marker has no line number. An unstaged deletion has no
 * remaining line in the working tree for a new comment to anchor to. */
export function takesNewComment(
	diffKind: PanelDiffKind,
	line: DiffLine,
): boolean {
	if (line.origin === "NoNewline") return false;
	return !(diffKind === "unstaged" && line.origin === "Delete");
}

/** The side of the split layout a line's grip and comment control sit on. An
 *  unchanged line draws on both sides and takes them on the new one. */
export function splitSide(line: DiffLine): Side {
	return line.origin === "Delete" ? "Old" : "New";
}

/** A diff line's background, by what the line does. */
export function lineBackground(origin: DiffOrigin): string {
	if (origin === "Add") return "var(--color-diff-add-bg)";
	if (origin === "Delete") return "var(--color-diff-delete-bg)";
	return "transparent";
}

/** A run of a line's text, split so that with invisibles shown each space or
 *  tab is a run of its own. `text` holds the real characters. `glyph` holds
 *  what shows for them, one · or → per character, and "" for visible text.
 *  The diff shows the glyph as its text; the merge editor keeps the real
 *  whitespace and floats the glyph over it. */
export interface InvisibleSegment {
	text: string;
	glyph: string;
	isInvisible: boolean;
	isTrailing: boolean;
}

/**
 * Detects the index where trailing whitespace begins in a string.
 * Returns the string length if there is no trailing whitespace.
 */
export function trailingWhitespaceStart(text: string): number {
	let i = text.length;
	while (i > 0 && (text[i - 1] === " " || text[i - 1] === "\t")) {
		i--;
	}
	return i;
}

/**
 * Splits a text segment into invisible/visible sub-segments.
 * Invisible segments keep their real characters in `text` and carry the
 * presentation glyph (space -> middle dot U+00B7, tab -> rightwards arrow
 * U+2192) in `glyph`. Only spaces and tabs are handled -- no line ending markers.
 *
 * CRITICAL: This function must be called AFTER slicing line.content by span
 * offsets. Span offsets index the whole line (UTF-16 code units), so slicing
 * a segment this function produced would misalign them.
 *
 * @param text - Already-sliced text segment
 * @param isTrailingRegion - Whether this segment falls within trailing whitespace
 */
export function splitInvisibles(
	text: string,
	isTrailingRegion: boolean,
): InvisibleSegment[] {
	if (!text) return [];

	const segments: InvisibleSegment[] = [];
	let current = "";
	let currentIsInvisible = false;

	function flush() {
		if (!current) return;
		segments.push({
			text: current,
			glyph: currentIsInvisible
				? current.replace(/ /g, "\u00B7").replace(/\t/g, "\u2192")
				: "",
			isInvisible: currentIsInvisible,
			isTrailing: currentIsInvisible && isTrailingRegion,
		});
		current = "";
	}

	for (const ch of text) {
		const invisible = ch === " " || ch === "\t";
		if (invisible !== currentIsInvisible) flush();
		current += ch;
		currentIsInvisible = invisible;
	}
	flush();

	return segments;
}

/** The text a diff line shows as code, without the break that ends it. */
export function codeLine(line: DiffLine): string {
	return line.content.replace(/\r?\n$/, "");
}
