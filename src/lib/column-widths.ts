import type { ColumnVisibility } from "./column-visibility.js";
import type { GraphCommit } from "./command-replies.js";
import {
	COLUMN_PADDING_X,
	DEFAULT_GRAPH_SETTINGS,
	LANE_WIDTH,
	PILL_FONT_BOLD,
} from "./graph-constants.js";
import { refRowChrome, rowPill } from "./ref-pill-data.js";
import { WIDEST_LABELS } from "./relative-time.js";
import type { MeasureText, TextFont } from "./text-measure.js";
import type { GraphDisplaySettings } from "./types.js";
import { isWipRow } from "./wip-row.js";

export interface ColumnWidths {
	ref: number;
	graph: number;
	diff: number;
	author: number;
	date: number;
	sha: number;
	// message is flex-1, no fixed width
}

export const DEFAULT_WIDTHS: ColumnWidths = {
	ref: 120,
	graph: LANE_WIDTH + 2 * COLUMN_PADDING_X,
	diff: 96,
	author: 60,
	date: 40,
	sha: 50,
};

/** Every column with a width of its own, which is every column but Message. */
export const SIZED_COLUMNS: readonly (keyof ColumnWidths)[] = Object.keys(
	DEFAULT_WIDTHS,
) as (keyof ColumnWidths)[];

export function isSizedColumn(name: unknown): name is keyof ColumnWidths {
	return typeof name === "string" && Object.hasOwn(DEFAULT_WIDTHS, name);
}

// The fonts the cells draw in. A width is only as good as the font it is
// measured in.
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
/** Size of the icon a header falls back to when its word no longer fits. */
export const HEADER_ICON_WIDTH = 12;

const HEADER_LABELS: Record<keyof ColumnWidths, string> = {
	ref: "Branch/Tag",
	graph: "Graph",
	diff: "Diff",
	author: "Author",
	date: "Date",
	sha: "SHA",
};

/** The width below which a header shows its icon instead of its word. */
export function headerMinWidths(
	measure: MeasureText,
): Record<keyof ColumnWidths, number> {
	const mins = {} as Record<keyof ColumnWidths, number>;
	for (const [column, label] of Object.entries(HEADER_LABELS)) {
		mins[column as keyof ColumnWidths] = measure(label, HEADER_FONT) + CELL_PAD;
	}
	return mins;
}

/** The narrowest each column may be. */
export type ColumnFloors = Record<keyof ColumnWidths, number>;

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
export function columnFloors(measure: MeasureText): ColumnFloors {
	return {
		ref: refRowChrome(0) + Math.ceil(measure("main", PILL_FONT_BOLD)),
		graph: LANE_WIDTH + CELL_PAD,
		diff: HEADER_ICON_WIDTH + CELL_PAD,
		author: AUTHOR_AVATAR_WIDTH + CELL_PAD,
		date: dateContentWidth(measure),
		sha: shaContentWidth(measure),
	};
}

/**
 * Whether the author cell has room for a few letters of the name beside the
 * avatar. Narrower, the cell shows the avatar alone rather than a letter and
 * an ellipsis.
 */
export function authorShowsName(width: number, measure: MeasureText): boolean {
	return (
		width >=
		AUTHOR_AVATAR_WIDTH + CELL_PAD + measure("Abc…", AUTHOR_CONTENT_FONT)
	);
}

/**
 * The narrowest Message may be squeezed to. It has no width of its own and takes
 * what the sized columns leave, so without a floor a narrow list drives the commit
 * subject, the column worth reading, to nothing.
 */
export const MESSAGE_FLOOR = 180;

/** What Message's floor takes from the row: the whole floor while Message shows. */
export function messageReserve(visible: ColumnVisibility): number {
	return visible.message ? MESSAGE_FLOOR : 0;
}

/**
 * The width Message holds before Author's name gives way to it: about the
 * fifty characters git asks a summary line to stay within.
 */
export const MESSAGE_FIT = 320;

/** What Message's fit asks of the row: the whole fit while Message shows. */
export function messageFit(visible: Pick<ColumnVisibility, "message">): number {
	return visible.message ? MESSAGE_FIT : 0;
}

/**
 * The narrowest the table lays out: every shown sized column at its width, and
 * Message at its floor. A list narrower than this scrolls sideways by the
 * difference.
 */
export function tableMinWidth(
	widths: ColumnWidths,
	visible: ColumnVisibility,
): number {
	let width = messageReserve(visible);
	for (const column of SIZED_COLUMNS) {
		if (visible[column]) width += widths[column];
	}

	return width;
}

/** Whether a header of this width has room for its word rather than its icon. */
export function showsHeaderLabel(width: number, labelMin: number): boolean {
	return width >= labelMin;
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
		if (isWipRow(commit) || commit.is_stash) continue;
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

/** Width that shows every lane. */
export function graphTargetWidth(
	maxColumns: number,
	laneWidth: number,
): number {
	return Math.max(maxColumns, 1) * laneWidth + CELL_PAD;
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
	settings: GraphDisplaySettings = DEFAULT_GRAPH_SETTINGS,
): number {
	let widest = 0;
	for (const commit of commits) {
		if (isWipRow(commit) || commit.is_stash) continue;
		if (commit.refs.length === 0) continue;

		const { primary, font } = rowPill(commit.refs);
		const width =
			measure(primary.short_name, font) +
			refRowChrome(commit.refs.length - 1, settings);

		if (width > widest) widest = width;
	}

	return widest;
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
const YIELD_ORDER: readonly (keyof ColumnWidths)[] = [
	"author",
	"diff",
	"ref",
	"graph",
];

export interface BudgetRequest {
	/** What each column's fit asks for, before its cap. */
	wanted: ColumnWidths;
	/** The columns the app lays out: shown, and not carrying a user width. */
	fitted: readonly (keyof ColumnWidths)[];
	/** The width the row lays its cells out in, 0 while the list is unmeasured. */
	rowWidth: number;
	/** The part of the row the fits may not use: user widths and Message's floor. */
	reserved: number;
	/**
	 * What Message holds before Author's name gives way, counted against the
	 * fits alone: a user width never moves Author, so the edge of a column
	 * dragged into Message stays under the pointer.
	 */
	messageFit: number;
	floors: ColumnFloors;
}

/**
 * The widths of the fitted columns. Each takes its fit up to its cap. Author
 * then narrows toward its avatar to leave Message its fit, and when together
 * the fits still overrun the budget they yield toward their floors in
 * YIELD_ORDER, so a layout the app chose fits the list whenever the list has
 * room for the floors. Every width moves with the row, a pixel at a time. An
 * unmeasured list has no budget, and only the pixel caps apply.
 */
export function shareBudget(request: BudgetRequest): Partial<ColumnWidths> {
	const { wanted, fitted, rowWidth, reserved, messageFit, floors } = request;
	const caps = fitCaps(rowWidth);
	const widths: Partial<ColumnWidths> = {};

	for (const column of fitted) {
		widths[column] = Math.max(
			floors[column],
			Math.min(caps[column], wanted[column]),
		);
	}
	if (rowWidth <= 0) return widths;

	yieldWidth(widths, floors, ["author"], rowWidth - messageFit);
	yieldWidth(widths, floors, YIELD_ORDER, rowWidth - reserved);

	return widths;
}

/** Narrows the columns toward their floors, in order, until they fit the budget. */
function yieldWidth(
	widths: Partial<ColumnWidths>,
	floors: ColumnFloors,
	order: readonly (keyof ColumnWidths)[],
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

/**
 * The widths every repository shared before they were stored per repository
 * (`column_widths`), made safe to lay out with. The pref file is plain JSON that
 * nothing upstream validates, and a width that is not a usable number reached the
 * drag clamp as NaN, which persisted itself and left the column unresizable.
 * A width that is merely large is not unsafe: it is the user's to choose. A usable
 * width is kept as stored, since loading it rounds it and holds it to its floor.
 */
export function sanitizeLegacyColumnWidths(stored: unknown): ColumnWidths {
	const record =
		typeof stored === "object" && stored !== null
			? (stored as Record<string, unknown>)
			: {};
	const widths = {} as ColumnWidths;

	for (const column of SIZED_COLUMNS) {
		const value = record[column];
		widths[column] = isUsableWidth(value) ? value : DEFAULT_WIDTHS[column];
	}

	return widths;
}

/**
 * A repository's stored user widths, made safe to lay out with, or undefined
 * when what is stored is not a record of them. A column whose stored width is
 * unusable is left out, so it fits its content rather than taking a default.
 */
export function sanitizeUserWidths(
	stored: unknown,
	floors: ColumnFloors,
): Partial<ColumnWidths> | undefined {
	if (!isUserWidthsRecord(stored)) return undefined;

	const widths: Partial<ColumnWidths> = {};
	for (const [column, value] of Object.entries(stored)) {
		if (!isSizedColumn(column) || !isUsableWidth(value)) continue;
		widths[column] = storedWidth(value, floors[column]);
	}

	return widths;
}

export function isUserWidthsRecord(
	stored: unknown,
): stored is Record<string, unknown> {
	return (
		typeof stored === "object" && stored !== null && !Array.isArray(stored)
	);
}

function isUsableWidth(value: unknown): value is number {
	return typeof value === "number" && Number.isFinite(value) && value > 0;
}

function storedWidth(value: number, floor: number): number {
	return Math.max(floor, Math.round(value));
}
