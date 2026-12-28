import {
	cutMiddle,
	type MiddleCut,
	measureTextWidth,
	type TextFont,
} from "../text-measure.js";

interface DrawnName {
	readonly text: string;
	readonly font: TextFont;
}

/** Cuts names in their middle where they do not fit side by side in `room`. Each has
 *  the same share of it, and what a short name leaves of its share goes to the others. */
export function cutNames<Name extends DrawnName>(
	names: readonly Name[],
	room: number,
): readonly (Name & { readonly cut: MiddleCut })[] {
	const share = widestShare(
		names.map(({ text, font }) => measureTextWidth(text, font)),
		room,
	);

	return names.map((name) => ({
		...name,
		cut: cutName(name.text, share, name.font),
	}));
}

export function cutName(name: string, room: number, font: TextFont): MiddleCut {
	return cutMiddle(name, room, (...pieces) =>
		pieces.reduce((total, piece) => total + measureTextWidth(piece, font), 0),
	);
}

function widestShare(widths: readonly number[], room: number): number {
	let left = room;
	let sharing = widths.length;

	for (const width of widths.toSorted((a, b) => a - b)) {
		const share = left / sharing;
		if (width > share) return share;

		left -= width;
		sharing -= 1;
	}

	return Number.POSITIVE_INFINITY;
}
