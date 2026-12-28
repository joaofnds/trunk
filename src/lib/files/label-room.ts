import { measureTextWidth, type TextFont } from "../text-measure.js";

export const PATH_FONT: TextFont = {
	family: "sans",
	weight: "regular",
	step: "callout",
};
export const NAME_FONT: TextFont = { ...PATH_FONT, weight: "semibold" };

/** What `gap-1` leaves between two parts of a label. */
const GAP = 4;

/** What the arrow between two paths takes of their room. */
export function arrowRoom(font: TextFont): number {
	return measureTextWidth("→", font) + 2 * GAP;
}

/** What a word ahead of a path takes of its room. */
export function wordRoom(word: string, font: TextFont): number {
	return measureTextWidth(word, font) + GAP;
}
