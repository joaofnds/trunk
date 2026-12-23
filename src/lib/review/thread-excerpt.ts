import type { MergedSpan, Side, Source, Thread } from "../command-replies.js";
import { gapLength } from "../diff/full-file-anchor.js";
import { type ThreadLocation, threadLocation } from "./thread-location.js";

type LineKind = "add" | "del" | "context" | "plain" | "gap";

interface ParsedLine {
	readonly kind: LineKind;
	/** The diff prefix, held apart from the code so a copy leaves it out. */
	readonly gutter: string;
	readonly content: string;
	/** How many lines a gap stands for. */
	readonly skipped: number;
}

/** One row of the code a thread was written on. */
export interface ExcerptLine extends ParsedLine {
	readonly spans: readonly MergedSpan[];
	readonly number: number | null;
}

/** The code a thread was written on, as it was then, or no lines for a thread
 *  that saved none. */
export function threadExcerpt(thread: Thread): readonly ExcerptLine[] {
	const location = threadLocation(thread);
	if (location === null || !thread.cached_excerpt) return [];

	const parsed = parseLines(
		thread.cached_excerpt,
		thread.anchor?.source ?? "FullFile",
	);
	const numbers = lineNumbers(parsed, thread.anchor?.side ?? "New", location);

	return dedent(
		parsed.map((line, at) => ({
			...line,
			spans: thread.excerpt_spans[at] ?? [],
			number: numbers[at],
		})),
	);
}

/** How many rows it takes to show `count` lines of code. An unchanged-lines
 *  marker is a row but stands for no line of the selection. */
export function rowsHolding(
	lines: readonly ExcerptLine[],
	count: number,
): number {
	let seen = 0;
	for (const [at, line] of lines.entries()) {
		if (line.kind !== "gap") seen += 1;
		if (seen === count) return at + 1;
	}

	return lines.length;
}

const DIFF_KINDS: ReadonlyMap<string, LineKind> = new Map([
	["+", "add"],
	["-", "del"],
	[" ", "context"],
]);

function parseLines(text: string, source: Source): ParsedLine[] {
	return text.split("\n").map(source === "Diff" ? diffLine : fileLine);
}

function diffLine(line: string): ParsedLine {
	const gutter = line.charAt(0);
	const kind = DIFF_KINDS.get(gutter);
	if (kind === undefined) return plainLine(line);

	return { kind, gutter, content: line.slice(1), skipped: 0 };
}

function fileLine(line: string): ParsedLine {
	const skipped = gapLength(line);
	if (skipped === null) return plainLine(line);

	return { kind: "gap", gutter: " ", content: line, skipped };
}

function plainLine(content: string): ParsedLine {
	return { kind: "plain", gutter: " ", content, skipped: 0 };
}

/** The anchored side's line numbers. A line only the other side holds has no
 *  number on this one, and a gap advances past the lines it stands for. */
function lineNumbers(
	lines: readonly ParsedLine[],
	side: Side,
	range: ThreadLocation,
): (number | null)[] {
	const otherSide = side === "New" ? "del" : "add";
	const first = firstNumber(lines, otherSide, range);
	if (first === null) return lines.map(() => null);

	let next = first;
	return lines.map((line) => {
		if (line.kind === otherSide) return null;
		if (line.kind === "gap") {
			next += line.skipped;
			return null;
		}

		const number = next;
		next += 1;
		return number;
	});
}

/** The range bounds the selected lines, while a diff excerpt also holds the
 *  unselected lines between them. So the first numbered line is known only when
 *  an end of the excerpt is a numbered line, or when the numbered lines fill
 *  the range exactly. Otherwise no number is shown rather than a wrong one. */
function firstNumber(
	lines: readonly ParsedLine[],
	otherSide: LineKind,
	range: ThreadLocation,
): number | null {
	if (lines[0]?.kind !== otherSide) return range.start;

	const numbered = lines.filter(
		(line) => line.kind !== otherSide && line.kind !== "gap",
	).length;
	if (lines.at(-1)?.kind !== otherSide) return range.end - numbered + 1;
	if (numbered === range.end - range.start + 1) return range.start;

	return null;
}

/** Drops the indent every line shares, so a block deep in a function keeps its
 *  shape without spending the card's width on it. */
function dedent(lines: readonly ExcerptLine[]): ExcerptLine[] {
	const indents = lines
		.filter((line) => line.kind !== "gap" && line.content.trim() !== "")
		.map((line) => line.content.length - line.content.trimStart().length);
	const indent = indents.length === 0 ? 0 : Math.min(...indents);

	return lines.map((line) =>
		line.kind === "gap"
			? line
			: {
					...line,
					content: line.content.slice(indent),
					spans: shiftSpans(line.spans, indent),
				},
	);
}

/** Moves each span back by the indent dropped before it, and drops a span that
 *  lies wholly inside that indent. */
function shiftSpans(spans: readonly MergedSpan[], by: number): MergedSpan[] {
	return spans
		.map((span) => ({
			...span,
			start: Math.max(0, span.start - by),
			end: span.end - by,
		}))
		.filter((span) => span.end > span.start);
}
