import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type { GraphCommit } from "../../../lib/command-replies.js";
import type { OverlayNode } from "../../../lib/graph/active-lanes.js";
import { HEAD_PILL_FONT } from "../../../lib/graph/graph-constants.js";
import { buildRefPills } from "../../../lib/graph/ref-pill-data.js";
import type { TextFont } from "../../../lib/text-measure.js";

// A proportional font, faked: digits and round glyphs are wider than the rest,
// so two strings of equal length can still measure differently, as they do on
// screen, and as the date rule depends on. No canvas, no jsdom.
const WIDE_GLYPH = /[0-9mwMW]/;

export function measureGlyphs(text: string): number {
	return Array.from(text).reduce(
		(w, ch) => w + (WIDE_GLYPH.test(ch) ? 10 : 6),
		0,
	);
}

// HEAD's pill renders heavier, so a metric that ignores the font cannot tell
// whether a width was measured in the font the pill is drawn in.
export function measureByFont(text: string, font: TextFont): number {
	return measureGlyphs(text) + (font === HEAD_PILL_FONT ? text.length : 0);
}

export function pillLabels(
	commits: readonly GraphCommit[],
	width: number,
): string[] {
	const nodes = commits.map(
		(_, y): OverlayNode => ({
			x: 0,
			y,
			colorIndex: 0,
			mark: "commit",
			isBranchTip: false,
		}),
	);

	return buildRefPills(nodes, commits, {
		width,
		measure: measureByFont,
		rowHeight: ROW_HEIGHT,
	}).map((pill) => pill.truncatedLabel);
}
