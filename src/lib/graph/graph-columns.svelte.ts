import { untrack } from "svelte";
import type { GraphCommit } from "../command-replies.js";
import { pageText } from "../page-text.svelte.js";
import { followDrag } from "../pointer-drag.js";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { measureTextWidth } from "../text-measure.js";
import { MESSAGE_FIT, MESSAGE_KEPT, shareBudget } from "./column-budget.js";
import {
	authorContentWidth,
	columnFloors,
	dateContentWidth,
	graphTargetWidth,
	headerMinWidths,
	messageContentWidth,
	refContentWidth,
	refFloor,
	shaContentWidth,
} from "./column-content.js";
import {
	type ColumnVisibility,
	columnVisibilityPreference,
} from "./column-visibility.js";
import {
	type ColumnWidths,
	DEFAULT_WIDTHS,
	SIZED_COLUMNS,
	type SizedColumn,
	sizedTotal,
	tableMinWidth,
	type WidthsByColumn,
} from "./column-widths.js";
import { loadUserWidths, saveUserWidths } from "./saved-column-widths.js";

/**
 * Message takes the space the sized columns leave, so the columns left of it
 * change width at their trailing edge and the ones right of it, held to the
 * row's end, at their leading edge. A drag or a key step along the edge that
 * moves widens the column by its distance times `growth`.
 */
export const COLUMN_EDGES = {
	trailing: { handle: "column", growth: 1 },
	leading: { handle: "column-leading", growth: -1 },
} as const;
export type ColumnEdge = keyof typeof COLUMN_EDGES;

interface ContentWidths
	extends Pick<ColumnWidths, "ref" | "author" | "date" | "sha"> {
	readonly refFloor: number;
	readonly message: number;
}

const NOTHING_MEASURED: ContentWidths = {
	ref: 0,
	refFloor: 0,
	message: 0,
	author: 0,
	date: 0,
	sha: 0,
};

function contentWidths(commits: readonly GraphCommit[]): ContentWidths {
	if (commits.length === 0) return NOTHING_MEASURED;

	return {
		ref: refContentWidth(commits, measureTextWidth),
		refFloor: refFloor(commits, measureTextWidth),
		message: messageContentWidth(commits, measureTextWidth),
		author: authorContentWidth(commits, measureTextWidth),
		date: dateContentWidth(measureTextWidth),
		sha: shaContentWidth(measureTextWidth),
	};
}

interface GraphColumnsView {
	readonly repository: () => string;
	readonly commits: () => readonly GraphCommit[];
	readonly laneCount: () => number;
	/** 0 until the list is measured. */
	readonly rowWidth: () => number;
}

export class GraphColumns {
	readonly headerMins = $derived(headerMinWidths(measureTextWidth));

	#content = $state.raw(NOTHING_MEASURED);
	readonly floors: ColumnWidths = $derived.by(() => {
		const floors = columnFloors(measureTextWidth);

		return { ...floors, ref: Math.max(floors.ref, this.#content.refFloor) };
	});
	readonly #visibility: LoadedPreference<ColumnVisibility>;
	readonly #chosen: LoadedPreference<WidthsByColumn>;
	readonly #userWidths: WidthsByColumn = $derived.by(() => {
		const widths: WidthsByColumn = {};
		for (const column of SIZED_COLUMNS) {
			const width = this.#chosen.value[column];
			if (width === undefined) continue;

			widths[column] = Math.max(this.floors[column], width);
		}

		return widths;
	});
	readonly #widths: ColumnWidths = $derived.by(() => ({
		...DEFAULT_WIDTHS,
		...this.#fits(),
		...this.#userWidths,
	}));

	/** Its own value, so the pills it cuts are laid out again only when it moves. */
	readonly refWidth = $derived(this.#widths.ref);
	readonly graphStart = $derived(this.visible.ref ? this.#widths.ref : 0);
	readonly graphWidth = $derived(this.visible.graph ? this.#widths.graph : 0);
	readonly #messageKept = $derived(this.visible.message ? MESSAGE_KEPT : 0);
	readonly tableMinWidth = $derived(tableMinWidth(this.#widths, this.visible));

	constructor(private readonly view: GraphColumnsView) {
		const repository = view.repository();
		this.#visibility = new LoadedPreference(
			columnVisibilityPreference(repository),
			"column visibility",
		);
		void this.#visibility.load();
		this.#chosen = new LoadedPreference(
			{
				defaultValue: {},
				read: () => loadUserWidths(repository),
				save: (widths) => saveUserWidths(repository, widths),
			},
			"the graph's column widths",
		);
		void this.#chosen.load();

		$effect(() => {
			pageText();
			untrack(() => this.remeasure(this.view.commits()));
		});
	}

	get settled(): boolean {
		return this.visibilitySettled && this.#chosen.settled;
	}

	/** Until then a column the user hid would show, and Diff would be counted. */
	get visibilitySettled(): boolean {
		return this.#visibility.settled;
	}

	get visible(): ColumnVisibility {
		return this.#visibility.value;
	}

	toggle(column: SizedColumn) {
		const shown = !this.visible[column];
		this.#visibility.changeWithoutSaving((columns) => ({
			...columns,
			[column]: shown,
		}));
		void this.#visibility.save();
	}

	get widths(): Readonly<ColumnWidths> {
		return this.#widths;
	}

	measure(page: readonly GraphCommit[]) {
		const widths = contentWidths(page);
		this.#content = {
			ref: Math.max(this.#content.ref, widths.ref),
			refFloor: Math.max(this.#content.refFloor, widths.refFloor),
			message: Math.max(this.#content.message, widths.message),
			author: Math.max(this.#content.author, widths.author),
			date: Math.max(this.#content.date, widths.date),
			sha: Math.max(this.#content.sha, widths.sha),
		};
	}

	remeasure(commits: readonly GraphCommit[]) {
		this.#content = contentWidths(commits);
	}

	/** One held to the row's end widens at its leading edge into Message, and
	 *  that edge stops where Message has only what it keeps: past it the fits would
	 *  yield instead, and the column would grow away from the pointer rather than
	 *  under it. A column left of Message has no ceiling, and neither has any
	 *  column while the list is unmeasured. */
	ceiling(column: SizedColumn, edge: ColumnEdge): number | undefined {
		const rowWidth = this.view.rowWidth();
		if (edge === "trailing" || rowWidth <= 0) return undefined;

		const messageRoom =
			rowWidth - sizedTotal(this.#widths, this.visible) - this.#messageKept;

		return this.#widths[column] + Math.max(0, messageRoom);
	}

	step(column: SizedColumn, edge: ColumnEdge, delta: number) {
		const width = this.#widths[column] + COLUMN_EDGES[edge].growth * delta;
		if (this.#resize(column, width, this.ceiling(column, edge))) {
			void this.#chosen.save();
		}
	}

	drag(column: SizedColumn, edge: ColumnEdge, press: MouseEvent) {
		const startWidth = this.#widths[column];
		const ceiling = this.ceiling(column, edge);
		let moved = false;
		followDrag(
			press,
			({ clientX }) => {
				const growth = COLUMN_EDGES[edge].growth * (clientX - press.clientX);
				if (this.#resize(column, startWidth + growth, ceiling)) moved = true;
			},
			() => {
				if (moved) void this.#chosen.save();
			},
		);
	}

	refit(column: SizedColumn) {
		this.#chosen.changeWithoutSaving(({ [column]: _, ...others }) => others);
		void this.#chosen.save();
	}

	#resize(
		column: SizedColumn,
		requested: number,
		ceiling = Number.POSITIVE_INFINITY,
	): boolean {
		const width = Math.max(this.floors[column], Math.min(ceiling, requested));
		if (width === this.#widths[column]) return false;

		this.#chosen.changeWithoutSaving((widths) => ({
			...widths,
			[column]: width,
		}));

		return true;
	}

	/** Every fit is laid out together because they share the budget the user's
	 *  own widths leave. */
	#fits(): Partial<ColumnWidths> {
		const shown = SIZED_COLUMNS.filter((column) => this.visible[column]);
		const chosen: WidthsByColumn = {};
		for (const column of shown) {
			const width = this.#userWidths[column];
			if (width !== undefined) chosen[column] = width;
		}

		return shareBudget({
			wanted: {
				ref: this.#content.ref || DEFAULT_WIDTHS.ref,
				graph: graphTargetWidth(this.view.laneCount()),
				diff: DEFAULT_WIDTHS.diff,
				author: this.#content.author || DEFAULT_WIDTHS.author,
				date: this.#content.date || DEFAULT_WIDTHS.date,
				sha: this.#content.sha || DEFAULT_WIDTHS.sha,
			},
			shown,
			userWidths: chosen,
			rowWidth: this.view.rowWidth(),
			longestSummaryWidth: this.visible.message
				? this.#content.message || MESSAGE_FIT
				: 0,
			messageKept: this.#messageKept,
			floors: this.floors,
			diffHeaderWordWidth: this.headerMins.diff,
		});
	}
}
