import { UNIT } from "../chrome-heights.js";
import type { TextFont } from "../text-measure.js";

export const LANE_WIDTH = 4 * UNIT;
export const DOT_RADIUS = 6;
export const EDGE_STROKE = 1.5;
export const MERGE_STROKE = 2;
export const PILL_STROKE = 1;

export const DASH = 3;

export const TABLE_INSET_X = UNIT;
export const COLUMN_PADDING_X = 2 * UNIT;

export const PILL_HEIGHT = 5 * UNIT;
export const PILL_PADDING_X = 6;
export const PILL_FONT_SIZE = 11;
export const PILL_FONT: TextFont = {
	family: "sans",
	weight: 500,
	sizePx: PILL_FONT_SIZE,
};
export const PILL_FONT_BOLD: TextFont = { ...PILL_FONT, weight: 700 };
export const PILL_GAP = 4;
export const BADGE_HEIGHT = 4 * UNIT;
export const BADGE_FONT_SIZE = 10;
export const ICON_WIDTH = 10;
export const ICON_GAP = 2;

let graphInstanceCount = 0;

/**
 * A number unique to one mounted commit graph, for scoping the ids of the SVG
 * definitions it references. Several repositories stay mounted at once and a
 * duplicated id resolves to the wrong one.
 */
export function nextGraphInstanceId(): number {
	graphInstanceCount += 1;
	return graphInstanceCount;
}
