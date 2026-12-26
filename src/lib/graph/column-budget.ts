import type { ColumnVisibility } from "./column-visibility.js";
import type {
	ColumnWidths,
	SizedColumn,
	WidthsByColumn,
} from "./column-widths.js";

/**
 * The width Message holds before Author's name gives way to it: about the
 * fifty characters git asks a summary line to stay within.
 */
export const MESSAGE_FIT = 320;

export function messageFit(visible: Pick<ColumnVisibility, "message">): number {
	return visible.message ? MESSAGE_FIT : 0;
}

/**
 * The most a fit may claim on its own. A user width is never held to it, and
 * Graph's cap is a share of the row rather than a pixel count.
 */
export const FIT_CAPS = { ref: 240, author: 160 } as const;

/** Graph fits at most this share of the row, the cap Git Graph's auto layout uses. */
const GRAPH_CAP_SHARE = 1 / 3;

/**
 * The order fits give up width in when together they overrun the budget:
 * Author first, since its avatar still names who wrote the commit, then Diff,
 * whose bar scales and loses no text, and Branch/Tag ahead of Graph because a
 * cut pill's name is a hover away while a lane past the edge is not. SHA and
 * Date fit at their floors and have nothing to give.
 */
const YIELD_ORDER: readonly SizedColumn[] = ["author", "diff", "ref", "graph"];

interface BudgetRequest {
	readonly wanted: ColumnWidths;
	readonly fitted: readonly SizedColumn[];
	readonly rowWidth: number;
	readonly reserved: number;
	/**
	 * What Message holds before Author's name gives way, counted against the
	 * fits alone: a user width never moves Author, so the edge of a column
	 * dragged into Message stays under the pointer.
	 */
	readonly messageFit: number;
	readonly floors: ColumnWidths;
}

export function shareBudget(request: BudgetRequest): Partial<ColumnWidths> {
	const { wanted, fitted, rowWidth, reserved, floors } = request;
	const caps = fitCaps(rowWidth);
	const widths: WidthsByColumn = {};

	for (const column of fitted) {
		widths[column] = Math.max(
			floors[column],
			Math.min(caps[column], wanted[column]),
		);
	}
	if (rowWidth <= 0) return widths;

	yieldWidth(widths, floors, ["author"], rowWidth - request.messageFit);
	yieldWidth(widths, floors, YIELD_ORDER, rowWidth - reserved);

	return widths;
}

function yieldWidth(
	widths: WidthsByColumn,
	floors: ColumnWidths,
	order: readonly SizedColumn[],
	budget: number,
): void {
	let overrun =
		Object.values(widths).reduce((sum, width) => sum + width, 0) - budget;

	for (const column of order) {
		if (overrun <= 0) return;

		const width = widths[column];
		if (width === undefined) continue;

		const given = Math.min(overrun, width - floors[column]);
		widths[column] = width - given;
		overrun -= given;
	}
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
