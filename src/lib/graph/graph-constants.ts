import { UNIT } from "../chrome-heights.js";
import type { TextFont } from "../text-measure.js";

export const LANE_WIDTH = 4 * UNIT;
export const DOT_RADIUS = 6;
export const EDGE_STROKE = 1.5;
export const MERGE_STROKE = 2;
export const PILL_STROKE = 1;
/** A hollow mark's stroke stays inside the size of a filled dot. */
export const OUTLINED_RADIUS = DOT_RADIUS - EDGE_STROKE / 2;
export const MERGE_RADIUS = DOT_RADIUS - MERGE_STROKE / 2;

export const DASH = 3;

export const TABLE_INSET_X = UNIT;
export const COLUMN_PADDING_X = 2 * UNIT;
export const COLUMN_HEAD_FONT: TextFont = {
	family: "sans",
	weight: "semibold",
	step: "callout",
};

export const PILL_HEIGHT = 5 * UNIT;
export const PILL_PADDING_X = 6;
export const PILL_FONT: TextFont = {
	family: "sans",
	weight: "medium",
	step: "small",
	insideSvg: true,
};
export const HEAD_PILL_FONT: TextFont = { ...PILL_FONT, weight: "semibold" };
export const PILL_GAP = 4;
export const BADGE_HEIGHT = 4 * UNIT;
export const ICON_WIDTH = 10;
export const ICON_GAP = 2;
