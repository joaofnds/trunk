/** How many colors tell authors apart, the `--author-N` tokens. */
export const AUTHOR_COLORS = 8;

/** The color of each of a file's authors, as the number of its token.
 *
 *  A name always asks for the same color, so an author keeps it from file to
 *  file. Where two of a file's authors ask for one, the second takes the next
 *  color fewest of the file's authors wear, so no two share one until there are
 *  more authors than colors. */
export function authorColors(
	names: Iterable<string>,
): ReadonlyMap<string, number> {
	const authors = Array.from(new Set(names)).sort();
	const colors = new Map<string, number>();
	const wearers = Array.from({ length: AUTHOR_COLORS }, () => 0);
	const give = (name: string, color: number) => {
		colors.set(name, color);
		wearers[color] += 1;
	};

	const clashing: string[] = [];
	for (const name of authors) {
		const color = askedColor(name);
		if (wearers[color] === 0) give(name, color);
		else clashing.push(name);
	}

	for (const name of clashing) {
		const fewest = Math.min(...wearers);
		give(
			name,
			nextColor(askedColor(name), (color) => wearers[color] === fewest),
		);
	}

	return colors;
}

/** The color `name` asks for, the same one every time. */
function askedColor(name: string): number {
	let hash = 0;
	for (const char of name) {
		hash = (Math.imul(hash, 31) + (char.codePointAt(0) ?? 0)) >>> 0;
	}

	return hash % AUTHOR_COLORS;
}

/** The first color from `start` round that `fits`. */
function nextColor(start: number, fits: (color: number) => boolean): number {
	const round = Array.from(
		{ length: AUTHOR_COLORS },
		(_, step) => (start + step) % AUTHOR_COLORS,
	);

	return round.find(fits) ?? start;
}
