import type { MergedSpan } from "../command-replies.js";

/** `text` holds the real characters, and `glyph` what shows for them, one · or
 *  → per character, and "" for visible text. */
interface InvisibleSegment {
	readonly text: string;
	readonly glyph: string;
	readonly isInvisible: boolean;
	readonly isTrailing: boolean;
}

/** Returns the string length if there is no trailing whitespace. */
export function trailingWhitespaceStart(text: string): number {
	let i = text.length;
	while (i > 0 && (text[i - 1] === " " || text[i - 1] === "\t")) {
		i--;
	}
	return i;
}

/** `trailingStart` counts from the start of `text`, so it is before 0 or past
 *  the end where `text` is a slice of its line. Slice first and split after,
 *  since span offsets count the line's own characters. */
export function invisibleKind(
	segment: InvisibleSegment,
): "inline" | "trailing" | undefined {
	if (segment.isTrailing) return "trailing";

	return segment.isInvisible ? "inline" : undefined;
}

export function marksOnlyWhitespace(
	line: string,
	spans: readonly MergedSpan[],
): boolean {
	return spans.every(
		(span) =>
			!span.emphasized || line.slice(span.start, span.end).trim() === "",
	);
}

export function splitInvisibles(
	text: string,
	trailingStart: number,
): InvisibleSegment[] {
	return Array.from(text.matchAll(/[ \t]+|[^ \t]+/g), (match) => {
		const run = match[0];
		const isInvisible = run.startsWith(" ") || run.startsWith("\t");

		return {
			text: run,
			glyph: isInvisible
				? run.replace(/ /g, "\u00B7").replace(/\t/g, "\u2192")
				: "",
			isInvisible,
			isTrailing: isInvisible && match.index >= trailingStart,
		};
	});
}
