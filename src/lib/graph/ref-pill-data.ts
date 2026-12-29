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

const BADGE_LETTER_WIDTH = TEXT_STEPS.caption * 0.7;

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

	return `+${count}`.length * BADGE_LETTER_WIDTH + PILL_PADDING_X * 2;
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

export function mainNameWidth(measure: MeasureText): number {
	return measure("main", HEAD_PILL_FONT);
}

/** The Branch/Tag column always has room for this much of a name, and the badge
 *  beside it goes before the name gets less: a detached HEAD's label whole, and
 *  of any other name as much as `main` takes. */
export function keptNameWidth(ref: RefLabel, measure: MeasureText): number {
	return ref.ref_type === "DetachedHead"
		? measure(ref.short_name, HEAD_PILL_FONT)
		: mainNameWidth(measure);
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
	readonly centerY: number;
	readonly width: number;
	readonly textWidth: number;
	readonly primary: RefLabel;
	readonly truncatedLabel: string;
	readonly isRemoteOnly: boolean;
	/** What the badge counts, or 0 where there is no room for a badge. */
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
	column: PillColumn,
): OverlayRefPill {
	const { cx, cy } = makePathContext(column.rowHeight);
	const { sorted, primary, font } = rowPill(refs);
	const others = sorted.length - 1;
	const label = fittedLabel(primary, font, others, column);

	return {
		x: COLUMN_PADDING_X,
		centerY: cy(node.y),
		width: pillWidth(label.text, label.width),
		textWidth: label.width,
		primary,
		truncatedLabel: label.text,
		isRemoteOnly: isRemoteOnlyRef(primary, sorted),
		overflowCount: label.count,
		allRefs: sorted,
		dotCx: cx(node.x),
		dotCy: cy(node.y),
		commitColorIndex: node.colorIndex,
		rowIndex: node.y,
		isHollow: node.mark === "merge",
	};
}

/** Adds a name to its chrome, as `refContentWidth` does, because a subtraction
 *  can round to less than the name the column was sized for. */
function fittedLabel(
	ref: RefLabel,
	font: TextFont,
	others: number,
	{ width, measure }: PillColumn,
): { text: string; width: number; count: number } {
	const nameWidth = measure(ref.short_name, font);
	const nameKept = Math.min(nameWidth, keptNameWidth(ref, measure));
	const count = nameKept + refRowChrome(others) <= width ? others : 0;

	const chrome = refRowChrome(count);
	const room = nameWidth + chrome <= width ? nameWidth : width - chrome;

	return { ...truncateMiddle(ref.short_name, room, font, measure), count };
}

/** A label's box is rounded up so sub-pixel text leaves no gap, and one with no
 *  room for even an ellipsis leaves the capsule to its icon. */
function pillWidth(label: string, textWidth: number): number {
	const labelWidth = label === "" ? 0 : ICON_GAP + Math.ceil(textWidth);

	return PILL_PADDING_X * 2 + ICON_WIDTH + labelWidth;
}
