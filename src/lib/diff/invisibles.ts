/** A run of a line's text, split so that with invisibles shown each space or
 *  tab is a run of its own. `text` holds the real characters. `glyph` holds
 *  what shows for them, one · or → per character, and "" for visible text.
 *  The diff shows the glyph as its text; the merge editor keeps the real
 *  whitespace and floats the glyph over it. */
export interface InvisibleSegment {
	readonly text: string;
	readonly glyph: string;
	readonly isInvisible: boolean;
	readonly isTrailing: boolean;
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
