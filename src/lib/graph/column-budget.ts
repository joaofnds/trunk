import { graphTargetWidth } from "./column-content.js";
import type {
	ColumnWidths,
	SizedColumn,
	WidthsByColumn,
} from "./column-widths.js";

/** About the fifty characters git asks a summary line to stay within. */
export const MESSAGE_FIT = 320;

/** What the other columns leave Message. It gives up more only to a graph at
 *  `LANES_KEPT` and to widths the user chose. */
export const MESSAGE_KEPT = 180;

/** About the seventy-two characters GitHub shows of a summary before it cuts it. */
export const MESSAGE_WHOLE = 460;

/** A user width is never held to these caps, and Graph's is a share of the row
 *  rather than a pixel count. */
export const FIT_CAPS = { ref: 240, author: 160 } as const;

/** The cap Git Graph's auto layout uses. */
const GRAPH_CAP_SHARE = 1 / 3;

/** With fewer, the dots of every branch stand in one column with no line between
 *  them, and the graph says nothing. */
const LANES_KEPT = 3;

/** Diff first, whose bar scales and loses no text. */
const YIELD_TO_SUMMARIES: readonly SizedColumn[] = ["diff", "author"];

/** Author first, since its avatar still names who wrote the commit, then Diff,
 *  whose bar scales and loses no text, and Branch/Tag ahead of Graph because a
 *  cut pill's name is a hover away while a lane past the edge is not. SHA and
 *  Date fit at their floors and have nothing to give. */
const YIELD_ORDER: readonly SizedColumn[] = ["author", "diff", "ref", "graph"];

const WIDEN_ORDER: readonly SizedColumn[] = ["ref", "author"];

interface BudgetRequest {
	readonly wanted: ColumnWidths;
	readonly shown: readonly SizedColumn[];
	/** The widths the user gave columns, which the fits make room for. */
	readonly userWidths: WidthsByColumn;
	readonly rowWidth: number;
	/** What the longest summary takes, or 0 while Message is hidden. */
	readonly longestSummaryWidth: number;
	readonly messageKept: number;
	readonly floors: ColumnWidths;
	/** The narrowest Diff whose header still shows its word. */
	readonly diffHeaderWordWidth: number;
}

/** The fits of the columns the user has not sized. Each of those the user did
 *  counts at its own fit until the row overruns, so sizing one moves no other
 *  and its edge stays under the pointer. */
export function shareBudget(request: BudgetRequest): Partial<ColumnWidths> {
	const { wanted, userWidths, rowWidth, longestSummaryWidth, floors } = request;
	const fits = cappedFits(request);
	if (rowWidth <= 0) return unchosen(fits, userWidths);

	const summaryStops = { ...floors, diff: request.diffHeaderWordWidth };
	yieldWidth(fits, summaryStops, {
		order: YIELD_TO_SUMMARIES,
		budget: rowWidth - Math.min(longestSummaryWidth, MESSAGE_FIT),
	});
	widen(fits, wanted, rowWidth - Math.min(longestSummaryWidth, MESSAGE_WHOLE));

	const widths = unchosen(fits, userWidths);
	const graphStop = Math.min(fits.graph ?? 0, graphTargetWidth(LANES_KEPT));
	yieldWidth(
		widths,
		{ ...floors, graph: graphStop },
		{
			order: YIELD_ORDER,
			budget: rowWidth - request.messageKept - total(userWidths),
		},
	);

	return widths;
}

function cappedFits({
	wanted,
	shown,
	rowWidth,
	floors,
}: BudgetRequest): WidthsByColumn {
	const caps = fitCaps(rowWidth);
	const fits: WidthsByColumn = {};
	for (const column of shown) {
		fits[column] = Math.max(
			floors[column],
			Math.min(caps[column], wanted[column]),
		);
	}

	return fits;
}

function yieldWidth(
	widths: WidthsByColumn,
	floors: ColumnWidths,
	{
		order,
		budget,
	}: { readonly order: readonly SizedColumn[]; readonly budget: number },
): void {
	let overrun = total(widths) - budget;

	for (const column of order) {
		if (overrun <= 0) return;

		const width = widths[column];
		if (width === undefined) continue;

		const given = Math.min(overrun, width - floors[column]);
		widths[column] = width - given;
		overrun -= given;
	}
}

function widen(
	widths: WidthsByColumn,
	wanted: ColumnWidths,
	budget: number,
): void {
	let spare = budget - total(widths);

	for (const column of WIDEN_ORDER) {
		if (spare <= 0) return;

		const width = widths[column];
		if (width === undefined || width >= wanted[column]) continue;

		const taken = Math.min(spare, wanted[column] - width);
		widths[column] = width + taken;
		spare -= taken;
	}
}

function unchosen(
	fits: WidthsByColumn,
	chosen: WidthsByColumn,
): WidthsByColumn {
	return Object.fromEntries(
		Object.entries(fits).filter(([column]) => !(column in chosen)),
	);
}

function total(widths: WidthsByColumn): number {
	return Object.values(widths).reduce((sum, width) => sum + width, 0);
}

function fitCaps(rowWidth: number): ColumnWidths {
	const uncapped = Number.POSITIVE_INFINITY;

	return {
		ref: FIT_CAPS.ref,
		graph: rowWidth > 0 ? Math.floor(rowWidth * GRAPH_CAP_SHARE) : uncapped,
		diff: uncapped,
		author: FIT_CAPS.author,
		date: uncapped,
		sha: uncapped,
	};
}
