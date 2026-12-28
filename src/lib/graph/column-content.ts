import type { GraphCommit } from "../command-replies.js";
import { WIDEST_LABELS } from "../relative-time.js";
import type { MeasureText, TextFont } from "../text-measure.js";
import type { ColumnWidths, SizedColumn } from "./column-widths.js";
import {
	COLUMN_HEAD_FONT,
	COLUMN_PADDING_X,
	HEAD_PILL_FONT,
	LANE_WIDTH,
} from "./graph-constants.js";
import { refRowChrome, rowPill } from "./ref-pill-data.js";

const AUTHOR_CONTENT_FONT: TextFont = {
	family: "sans",
	weight: "regular",
	step: "callout",
};
const MESSAGE_CONTENT_FONT: TextFont = {
	family: "sans",
	weight: "regular",
	step: "body",
};
const DATE_CONTENT_FONT: TextFont = {
	family: "sans",
	weight: "regular",
	step: "small",
};
const SHA_CONTENT_FONT: TextFont = {
	family: "mono",
	weight: "regular",
	step: "small",
};

/** The initials avatar's diameter and the gap before the name. */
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
	const widthOf = (label: string) =>
		measure(label, COLUMN_HEAD_FONT) + CELL_PAD;

	return {
		ref: widthOf(HEADER_LABELS.ref),
		graph: widthOf(HEADER_LABELS.graph),
		diff: widthOf(HEADER_LABELS.diff),
		author: widthOf(HEADER_LABELS.author),
		date: widthOf(HEADER_LABELS.date),
		sha: widthOf(HEADER_LABELS.sha),
	};
}

/** Sized for the cell's content, never for the header word, because a header
 *  too narrow for its word shows an icon. The graph's floor is one lane,
 *  Author's is the avatar alone, and Branch/Tag's is HEAD's `main` pill whole.
 *  SHA's and Date's are their whole text, since a cut hash or age reads as
 *  nothing. */
export function columnFloors(measure: MeasureText): ColumnWidths {
	return {
		ref: refRowChrome(0) + Math.ceil(measure("main", HEAD_PILL_FONT)),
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

/** 0 when the page holds nothing to measure. Callers keep the running maximum
 *  across pages. */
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

/** 0 when the page holds nothing to measure. Callers keep the running maximum
 *  across pages. */
export function messageContentWidth(
	commits: readonly GraphCommit[],
	measure: MeasureText,
): number {
	let widest = 0;
	for (const { summary } of commits) {
		const width = Math.ceil(measure(summary, MESSAGE_CONTENT_FONT)) + CELL_PAD;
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

/** 0 when the page carries no refs. The width counts the row chrome `refPill`
 *  subtracts from the column, so a column at this width truncates nothing.
 *  Callers keep the running maximum across pages. */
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
