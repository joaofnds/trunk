import { itemAt } from "../item-at.js";

/** As many as the `--author-N` tokens. */
export const AUTHOR_COLORS = 8;

const HASH_FACTOR = 31;

export function authorColors(
	names: Iterable<string>,
): ReadonlyMap<string, number> {
	const authors = Array.from(new Set(names)).sort();
	const colors = new Map<string, number>();
	const wearers = Array.from({ length: AUTHOR_COLORS }, () => 0);
	const give = (name: string, color: number) => {
		colors.set(name, color);
		wearers[color] = itemAt(wearers, color) + 1;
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

function askedColor(name: string): number {
	let hash = 0;
	for (const char of name) {
		hash = (Math.imul(hash, HASH_FACTOR) + (char.codePointAt(0) ?? 0)) >>> 0;
	}

	return hash % AUTHOR_COLORS;
}

function nextColor(start: number, fits: (color: number) => boolean): number {
	const round = Array.from(
		{ length: AUTHOR_COLORS },
		(_, step) => (start + step) % AUTHOR_COLORS,
	);

	return round.find(fits) ?? start;
}
