/** `text` holds the real characters, and `glyph` what shows for them, one · or
 *  → per character, and "" for visible text. */
interface InvisibleSegment {
	readonly text: string;
	readonly glyph: string;
	readonly isInvisible: boolean;
	readonly isTrailing: boolean;
}

export function trailingWhitespaceStart(text: string): number {
	let start = text.length;
	while (start > 0 && (text[start - 1] === " " || text[start - 1] === "\t")) {
		start--;
	}

	return start;
}

export function invisibleKind(
	segment: InvisibleSegment,
): "inline" | "trailing" | undefined {
	if (segment.isTrailing) return "trailing";

	return segment.isInvisible ? "inline" : undefined;
}

/** `trailingStart` counts from the start of `text`, so it is before 0 or past
 *  the end where `text` is a slice of its line. Slice first and split after,
 *  since span offsets count the line's own characters. */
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
