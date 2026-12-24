import { UNIT } from "../chrome-heights.js";
import type { TextFont } from "../text-measure.js";

export const LANE_WIDTH = 4 * UNIT;
export const DOT_RADIUS = 6;
export const EDGE_STROKE = 1.5;
export const MERGE_STROKE = 2;
export const PILL_STROKE = 1;

/** The length of each dash, and of each gap, in the graph's dashed strokes. */
export const DASH = 3;

// Column layout constants
/** How far the header and the rows stand in from the pane's edges. */
export const TABLE_INSET_X = UNIT;
/** The space every column keeps each side of its content, in the header and in
 *  every row, so a divider on the edge between two columns sits midway between
 *  their labels and each label stands over what its column holds. */
export const COLUMN_PADDING_X = 2 * UNIT;

// Ref pill constants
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
export const ICON_GAP = 2; // flex gap between icon and text in pill foreignObject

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
