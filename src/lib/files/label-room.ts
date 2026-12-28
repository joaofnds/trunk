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

/** What a browser may add to texts by rounding each of their boxes up. */
const ROUNDING = 0.1;

/** The width a part of a label asks for, whatever it shows. A part that asked for the
 *  room its shortened text takes would never get the rest back. */
export function wholeWidth(room: number): string {
	return `${room + ROUNDING}px`;
}
