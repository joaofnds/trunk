import type { GraphCommit, RefLabel, RefType } from "../command-replies.js";
import {
	type MeasureText,
	type TextFont,
	truncateMiddle,
} from "../text-measure.js";
import type { OverlayNode } from "./active-lanes.js";
import {
	BADGE_FONT_SIZE,
	COLUMN_PADDING_X,
	DOT_RADIUS,
	ICON_GAP,
	ICON_WIDTH,
	LANE_WIDTH,
	PILL_FONT,
	PILL_FONT_BOLD,
	PILL_GAP,
	PILL_PADDING_X,
} from "./graph-constants.js";
import { makePathContext } from "./overlay-paths.js";

/** Which type of ref a row names first: lower comes first. */
const TYPE_ORDER: Record<RefType, number> = {
	LocalBranch: 0,
	Tag: 1,
	Stash: 2,
	RemoteBranch: 3,
};

/** HEAD's branch first, then local branches, tags, stashes and remote ones. */
export function sortRefs(refs: readonly RefLabel[]): RefLabel[] {
	return refs.toSorted(
		(a, b) =>
			Number(b.is_head) - Number(a.is_head) ||
			TYPE_ORDER[a.ref_type] - TYPE_ORDER[b.ref_type],
	);
}

/** Whether a ref is a remote branch on a commit with no local branch or tag. */
function isRemoteOnlyRef(ref: RefLabel, allRefs: readonly RefLabel[]): boolean {
	if (ref.ref_type !== "RemoteBranch") return false;

	return !allRefs.some(
		(r) => r !== ref && (r.ref_type === "LocalBranch" || r.ref_type === "Tag"),
	);
}

/**
 * Width of the "+N" badge that folds `count` more refs, 0 for none. The layout
 * reserves this and the renderer draws it, so the badge always fits the room
 * the pill left for it.
 */
export function overflowBadgeWidth(count: number): number {
	if (count <= 0) return 0;

	return `+${count}`.length * BADGE_FONT_SIZE * 0.7 + PILL_PADDING_X * 2;
}

/**
 * The pill a row draws: its highest-priority ref, in the font that ref renders
 * in, with the rest folded into its badge.
 */
export function rowPill(refs: readonly RefLabel[]): {
	sorted: readonly RefLabel[];
	primary: RefLabel;
	font: TextFont;
} {
	const sorted = sortRefs(refs);
	const primary = sorted[0];

	return {
		sorted,
		primary,
		font: primary.is_head ? PILL_FONT_BOLD : PILL_FONT,
	};
}

/**
 * Everything on a ref row but the label's text: the column's inset each side,
 * the gap that mirrors the dot's inset, the pill's padding, its icon, and the
 * "+N" badge when `overflowCount` refs are folded into one. A column this much
 * wider than a label shows that label whole.
 */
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

/** A pill placed in the overlay, in pixels from its top left. */
export interface OverlayRefPill {
	readonly x: number;
	/** The middle of the pill's height. */
	readonly y: number;
	readonly width: number;
	readonly textWidth: number;
	/** The ref the pill names, first in `allRefs`. */
	readonly primary: RefLabel;
	readonly truncatedLabel: string;
	readonly isRemoteOnly: boolean;
	readonly overflowCount: number;
	/** The hovered row's lane name: a real pill, drawn dimmed. */
	readonly isGhost?: boolean;
	readonly allRefs: readonly RefLabel[];
	readonly dotCx: number;
	readonly dotCy: number;
	readonly commitColorIndex: number;
	readonly rowIndex: number;
	/** Whether the commit's dot is a merge's, drawn as an outline. */
	readonly isHollow: boolean;
}

/** The column the ref pills sit in. */
export interface PillColumn {
	readonly width: number;
	readonly measure: MeasureText;
	readonly rowHeight: number;
}

/** The pill of every loaded commit that carries refs. Each node's row is its
 *  commit's place in `commits`. */
export function buildRefPills(
	nodes: readonly OverlayNode[],
	commits: readonly GraphCommit[],
	column: PillColumn,
): OverlayRefPill[] {
	return nodes.flatMap((node) => {
		const refs = commits[node.y].refs;
		if (node.isWip || node.isStash || refs.length === 0) return [];

		return [refPill(node, refs, column)];
	});
}

/** The pill that names `refs` on a node's row, joined to its dot. */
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
		isHollow: node.isMerge,
	};
}

/** A label's box is rounded up so sub-pixel text leaves no gap, and one with no
 *  room for even an ellipsis leaves the capsule to its icon. */
function pillWidth(label: string, textWidth: number): number {
	const labelWidth = label === "" ? 0 : ICON_GAP + Math.ceil(textWidth);

	return PILL_PADDING_X * 2 + ICON_WIDTH + labelWidth;
}
