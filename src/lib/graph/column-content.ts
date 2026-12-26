import type { GraphCommit } from "../command-replies.js";
import { WIDEST_LABELS } from "../relative-time.js";
import type { MeasureText, TextFont } from "../text-measure.js";
import type { ColumnWidths, SizedColumn } from "./column-widths.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	PILL_FONT_BOLD,
} from "./graph-constants.js";
import { refRowChrome, rowPill } from "./ref-pill-data.js";

const HEADER_FONT: TextFont = { family: "sans", weight: 600, sizePx: 12 };
const AUTHOR_CONTENT_FONT: TextFont = {
	family: "sans",
	weight: 400,
	sizePx: 12,
};
const DATE_CONTENT_FONT: TextFont = { family: "sans", weight: 400, sizePx: 11 };
const SHA_CONTENT_FONT: TextFont = { family: "mono", weight: 400, sizePx: 11 };

/** The author cell reserves the initials avatar (diameter + gap) before the name. */
export const AUTHOR_AVATAR_WIDTH = 18 + 8;

const CELL_PAD = 2 * COLUMN_PADDING_X;
export const HEADER_ICON_WIDTH = 12;

export const HEADER_LABELS: Readonly<Record<SizedColumn, string>> = {
	ref: "Branch/Tag",
	graph: "Graph",
	diff: "Diff",
	author: "Author",
	date: "Date",
	sha: "SHA",
};

export function headerMinWidths(measure: MeasureText): ColumnWidths {
	const widthOf = (label: string) => measure(label, HEADER_FONT) + CELL_PAD;

	return {
		ref: widthOf(HEADER_LABELS.ref),
		graph: widthOf(HEADER_LABELS.graph),
		diff: widthOf(HEADER_LABELS.diff),
		author: widthOf(HEADER_LABELS.author),
		date: widthOf(HEADER_LABELS.date),
		sha: widthOf(HEADER_LABELS.sha),
	};
}

/**
 * The narrowest each column may be dragged. Sized for the cell's content, never
 * for the header word: a header too narrow for its word shows an icon, so the
 * word cannot be what stops the drag. The graph's floor is one lane, which is
 * the single line of commits the column exists to show. Author's is the avatar
 * alone, its name then on hover. Branch/Tag's is HEAD's
 * `main` pill whole, its label measured in the bold font HEAD draws in and
 * rounded up as the pill rounds its label's box; narrower, every pill is cut to a
 * sliver of capsule and icon. SHA's and Date's are their whole text, since a
 * cut hash or age reads as nothing.
 */
export function columnFloors(measure: MeasureText): ColumnWidths {
	return {
		ref: refRowChrome(0) + Math.ceil(measure("main", PILL_FONT_BOLD)),
		graph: LANE_WIDTH + CELL_PAD,
		diff: HEADER_ICON_WIDTH + CELL_PAD,
		author: AUTHOR_AVATAR_WIDTH + CELL_PAD,
		date: dateContentWidth(measure),
		sha: shaContentWidth(measure),
	};
}

export function authorShowsName(width: number, measure: MeasureText): boolean {
	return (
		width >=
		AUTHOR_AVATAR_WIDTH + CELL_PAD + measure("Abc…", AUTHOR_CONTENT_FONT)
	);
}

/**
 * Width the author column needs for this page of commits, or 0 when the page
 * holds nothing to measure. Callers keep the running maximum across pages.
 */
export function authorContentWidth(
	commits: readonly GraphCommit[],
	measure: MeasureText,
): number {
	let widest = 0;
	for (const commit of commits) {
		if (commit.is_stash) continue;

		const width =
			Math.ceil(measure(commit.author_name, AUTHOR_CONTENT_FONT)) +
			CELL_PAD +
			AUTHOR_AVATAR_WIDTH;
		if (width > widest) widest = width;
	}
	return widest;
}

/**
 * The date cell holds a relative label that changes as the commit ages, so the
 * column is sized for the widest label the clock can produce. Sizing it to the
 * labels currently on screen makes the column jump a minute later.
 */
export function dateContentWidth(measure: MeasureText): number {
	const widest = Math.max(
		...WIDEST_LABELS.map((label) => measure(label, DATE_CONTENT_FONT)),
	);
	return Math.ceil(widest) + CELL_PAD;
}

export function shaContentWidth(measure: MeasureText): number {
	return Math.ceil(measure("0000000", SHA_CONTENT_FONT)) + CELL_PAD;
}

export function graphTargetWidth(laneCount: number): number {
	return Math.max(laneCount, 1) * LANE_WIDTH + CELL_PAD;
}

/**
 * Width the ref column needs to show this page's widest pill in full, or 0 when
 * the page carries no refs: the widest label plus the row chrome
 * `refPill` subtracts from the column, so a column at this width
 * truncates nothing. Callers keep the running maximum across pages, as the author column does.
 */
export function refContentWidth(
	commits: readonly GraphCommit[],
	measure: MeasureText,
): number {
	let widest = 0;
	for (const commit of commits) {
		if (commit.is_stash) continue;

		if (commit.refs.length === 0) continue;

		const { primary, font } = rowPill(commit.refs);
		const width =
			measure(primary.short_name, font) + refRowChrome(commit.refs.length - 1);

		if (width > widest) widest = width;
	}

	return widest;
}
