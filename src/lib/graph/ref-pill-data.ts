import type { RefLabel, RefType } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import {
	type MeasureText,
	type TextFont,
	truncateMiddle,
} from "../text-measure.js";
import { TEXT_STEPS } from "../type-scale.js";
import type { OverlayNode } from "./active-lanes.js";
import {
	COLUMN_PADDING_X,
	DOT_RADIUS,
	HEAD_PILL_FONT,
	ICON_GAP,
	ICON_WIDTH,
	LANE_WIDTH,
	PILL_FONT,
	PILL_GAP,
	PILL_PADDING_X,
} from "./graph-constants.js";
import { makePathContext } from "./overlay-paths.js";
import { type GraphRow, WipRow } from "./wip-row.js";

const TYPE_ORDER: Record<RefType, number> = {
	DetachedHead: 0,
	LocalBranch: 1,
	Tag: 2,
	Stash: 3,
	RemoteBranch: 4,
};

export function sortRefs(refs: readonly RefLabel[]): RefLabel[] {
	return refs.toSorted(
		(a, b) =>
			Number(b.is_head) - Number(a.is_head) ||
			TYPE_ORDER[a.ref_type] - TYPE_ORDER[b.ref_type],
	);
}

function isRemoteOnlyRef(ref: RefLabel, allRefs: readonly RefLabel[]): boolean {
	if (ref.ref_type !== "RemoteBranch") return false;

	return !allRefs.some(
		(r) => r !== ref && (r.ref_type === "LocalBranch" || r.ref_type === "Tag"),
	);
}

export function overflowBadgeWidth(count: number): number {
	if (count <= 0) return 0;

	return `+${count}`.length * TEXT_STEPS.caption * 0.7 + PILL_PADDING_X * 2;
}

export function rowPill(refs: readonly RefLabel[]): {
	sorted: readonly RefLabel[];
	primary: RefLabel;
	font: TextFont;
} {
	const sorted = sortRefs(refs);
	const primary = itemAt(sorted, 0);

	return {
		sorted,
		primary,
		font: primary.is_head ? HEAD_PILL_FONT : PILL_FONT,
	};
}

export function refRowChrome(overflowCount: number): number {
	const dotInset = LANE_WIDTH / 2 - DOT_RADIUS;
	const badge =
		overflowCount > 0 ? PILL_GAP + overflowBadgeWidth(overflowCount) : 0;

	return (
		2 * COLUMN_PADDING_X +
		dotInset +
		PILL_PADDING_X * 2 +
		ICON_WIDTH +
		ICON_GAP +
		badge
	);
}

export interface OverlayRefPill {
	readonly x: number;
	/** The middle of the pill's height. */
	readonly y: number;
	readonly width: number;
	readonly textWidth: number;
	readonly primary: RefLabel;
	readonly truncatedLabel: string;
	readonly isRemoteOnly: boolean;
	readonly overflowCount: number;
	readonly isGhost?: boolean;
	readonly allRefs: readonly RefLabel[];
	readonly dotCx: number;
	readonly dotCy: number;
	readonly commitColorIndex: number;
	readonly rowIndex: number;
	readonly isHollow: boolean;
}

export interface PillColumn {
	readonly width: number;
	readonly measure: MeasureText;
	readonly rowHeight: number;
}

export function buildRefPills(
	nodes: readonly OverlayNode[],
	rows: readonly GraphRow[],
	column: PillColumn,
): OverlayRefPill[] {
	return nodes.flatMap((node) => {
		const row = itemAt(rows, node.y);
		if (row instanceof WipRow || row.is_stash || row.refs.length === 0) {
			return [];
		}

		return [refPill(node, row.refs, column)];
	});
}

export function refPill(
	node: OverlayNode,
	refs: readonly RefLabel[],
	{ width, measure, rowHeight }: PillColumn,
): OverlayRefPill {
	const { cx, cy } = makePathContext(rowHeight);
	const { sorted, primary, font } = rowPill(refs);
	const overflowCount = sorted.length - 1;
	const { text: truncatedLabel, width: textWidth } = truncateMiddle(
		primary.short_name,
		width - refRowChrome(overflowCount),
		font,
		measure,
	);

	return {
		x: COLUMN_PADDING_X,
		y: cy(node.y),
		width: pillWidth(truncatedLabel, textWidth),
		textWidth,
		primary,
		truncatedLabel,
		isRemoteOnly: isRemoteOnlyRef(primary, sorted),
		overflowCount,
		allRefs: sorted,
		dotCx: cx(node.x),
		dotCy: cy(node.y),
		commitColorIndex: node.colorIndex,
		rowIndex: node.y,
		isHollow: node.mark === "merge",
	};
}

/** A label's box is rounded up so sub-pixel text leaves no gap, and one with no
 *  room for even an ellipsis leaves the capsule to its icon. */
function pillWidth(label: string, textWidth: number): number {
	const labelWidth = label === "" ? 0 : ICON_GAP + Math.ceil(textWidth);

	return PILL_PADDING_X * 2 + ICON_WIDTH + labelWidth;
}
