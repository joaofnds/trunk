import { untrack } from "svelte";
import { fromStore } from "svelte/store";
import {
	authorContentWidth,
	type ColumnWidths,
	columnFloors,
	DEFAULT_WIDTHS,
	dateContentWidth,
	graphTargetWidth,
	headerMinWidths,
	messageFit,
	messageReserve,
	refContentWidth,
	SIZED_COLUMNS,
	shaContentWidth,
	shareBudget,
	tableMinWidth,
} from "./column-widths.js";
import type { GraphCommit } from "./command-replies.js";
import { LANE_WIDTH } from "./graph-constants.js";
import { pageFonts } from "./page-fonts.svelte.js";
import {
	columnVisibilityPreference,
	loadUserWidths,
	saveUserWidths,
} from "./store.js";
import { measureTextWidth } from "./text-measure.js";
import { showToast } from "./toast.svelte.js";

export type SizedColumn = keyof ColumnWidths;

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

type ContentWidths = Pick<ColumnWidths, "ref" | "author" | "date" | "sha">;

const NOTHING_MEASURED: ContentWidths = { ref: 0, author: 0, date: 0, sha: 0 };

function contentWidths(commits: readonly GraphCommit[]): ContentWidths {
	if (commits.length === 0) return NOTHING_MEASURED;

	return {
		ref: refContentWidth(commits, measureTextWidth),
		author: authorContentWidth(commits, measureTextWidth),
		date: dateContentWidth(measureTextWidth),
		sha: shaContentWidth(measureTextWidth),
	};
}

interface GraphColumnsView {
	readonly repository: () => string;
	readonly commits: () => GraphCommit[];
	readonly laneCount: () => number;
	/** The width the rows lay their cells out in, 0 until the list is measured. */
	readonly rowWidth: () => number;
}

/** The commit graph's columns: which show, and how wide each is laid out. */
export class GraphColumns {
	readonly #preference = fromStore(columnVisibilityPreference);
	readonly visible = $derived(this.#preference.current.value);
	/** Whether `visible` is the stored choice yet, rather than the default. */
	readonly visibilityResolved = $derived(this.#preference.current.resolved);

	readonly headerMins = $derived(headerMinWidths(measureTextWidth));
	readonly floors = $derived(columnFloors(measureTextWidth));

	#widths = $state.raw<ColumnWidths>({ ...DEFAULT_WIDTHS });
	/** The widest content each column has held, which its fit asks for. */
	#content = $state.raw(NOTHING_MEASURED);
	/** The columns whose width the user set, which no fit may change. */
	#userSized = $state.raw<ReadonlySet<SizedColumn>>(new Set());
	/** The graph mounts with its repository tab, so a drag or a double-click can
	 *  come before the stored widths are read. The restore leaves these alone. */
	readonly #sizedSinceMount = new Set<SizedColumn>();
	/** Whether the stored widths were read. A save replaces every one of them, so
	 *  it waits for this, and after a failed read it reads again first, or it
	 *  would erase the widths that read could not bring back. */
	#restored: Promise<boolean> = Promise.resolve(true);

	/** Its own value, so the pills it cuts are laid out again only when it moves. */
	readonly refWidth = $derived(this.#widths.ref);
	/** Where the Graph column starts in the table, before any sideways scroll. */
	readonly graphStart = $derived(this.visible.ref ? this.#widths.ref : 0);
	/** How wide the Graph column is laid out: nothing while it is hidden. */
	readonly graphWidth = $derived(this.visible.graph ? this.#widths.graph : 0);
	readonly tableMinWidth = $derived(tableMinWidth(this.#widths, this.visible));
	readonly #userWidth = $derived(
		[...this.#userSized]
			.filter((column) => this.visible[column])
			.reduce((total, column) => total + this.#widths[column], 0),
	);

	constructor(private readonly view: GraphColumnsView) {
		$effect(() => {
			this.#restored = this.#restore();
		});
		$effect(() => {
			pageFonts();
			untrack(() => this.remeasure(this.view.commits()));
		});
		$effect(() => this.#fit());
	}

	get widths(): Readonly<ColumnWidths> {
		return this.#widths;
	}

	/** Makes room for a page added to the rows already measured. */
	measure(page: readonly GraphCommit[]) {
		const widths = contentWidths(page);
		this.#content = {
			ref: Math.max(this.#content.ref, widths.ref),
			author: Math.max(this.#content.author, widths.author),
			date: Math.max(this.#content.date, widths.date),
			sha: Math.max(this.#content.sha, widths.sha),
		};
	}

	/** Measures `commits` in place of every row measured before. */
	remeasure(commits: readonly GraphCommit[]) {
		this.#content = contentWidths(commits);
	}

	/**
	 * The widest a drag or a key may make a column. One held to the row's end
	 * widens at its leading edge into Message, and that edge stops where Message
	 * reaches its floor: past it the fits would yield instead, and the column would
	 * grow away from the pointer rather than under it. A column left of Message has
	 * no ceiling, and neither has any column while the list is unmeasured.
	 */
	ceiling(column: SizedColumn, edge: ColumnEdge): number | undefined {
		const rowWidth = this.view.rowWidth();
		if (edge === "trailing" || rowWidth <= 0) return undefined;

		const messageRoom = rowWidth - this.tableMinWidth;
		return this.#widths[column] + Math.max(0, messageRoom);
	}

	step(column: SizedColumn, edge: ColumnEdge, delta: number) {
		const width = this.#widths[column] + COLUMN_EDGES[edge].growth * delta;
		if (this.#resize(column, width, this.ceiling(column, edge))) this.#store();
	}

	/** Follows the pointer from a press on the column's edge to its release. */
	drag(column: SizedColumn, edge: ColumnEdge, press: MouseEvent) {
		press.preventDefault();
		const startWidth = this.#widths[column];
		const ceiling = this.ceiling(column, edge);
		let moved = false;

		const onMouseMove = ({ clientX }: MouseEvent) => {
			const growth = COLUMN_EDGES[edge].growth * (clientX - press.clientX);
			if (this.#resize(column, startWidth + growth, ceiling)) moved = true;
		};
		const onMouseUp = () => {
			window.removeEventListener("mousemove", onMouseMove);
			window.removeEventListener("mouseup", onMouseUp);
			if (moved) this.#store();
		};

		window.addEventListener("mousemove", onMouseMove);
		window.addEventListener("mouseup", onMouseUp);
	}

	/** Hands a column back to its fit, the one way out of a user width. */
	refit(column: SizedColumn) {
		const remaining = new Set(this.#userSized);
		remaining.delete(column);
		this.#userSized = remaining;
		this.#sizedSinceMount.add(column);

		this.#store();
	}

	#resize(
		column: SizedColumn,
		requested: number,
		ceiling = Number.POSITIVE_INFINITY,
	): boolean {
		const width = Math.max(this.floors[column], Math.min(ceiling, requested));
		if (width === this.#widths[column]) return false;

		if (!this.#userSized.has(column))
			this.#userSized = new Set([...this.#userSized, column]);
		this.#sizedSinceMount.add(column);
		this.#widths = { ...this.#widths, [column]: width };

		return true;
	}

	/** Every fit is laid out by one effect because they share one budget, which
	 *  separate writers of the same object cannot do. It writes the widths, so it
	 *  reads them untracked; the user widths it leaves room for arrive through
	 *  `#userWidth`, which changes only when those widths do. A user width is held
	 *  to its floor here too, since a font that widens raises the floor under it. */
	#fit() {
		const fits = shareBudget({
			wanted: {
				ref: this.#content.ref || DEFAULT_WIDTHS.ref,
				graph: graphTargetWidth(this.view.laneCount(), LANE_WIDTH),
				diff: DEFAULT_WIDTHS.diff,
				author: this.#content.author || DEFAULT_WIDTHS.author,
				date: this.#content.date || DEFAULT_WIDTHS.date,
				sha: this.#content.sha || DEFAULT_WIDTHS.sha,
			},
			fitted: SIZED_COLUMNS.filter(
				(column) => this.visible[column] && !this.#userSized.has(column),
			),
			rowWidth: this.view.rowWidth(),
			reserved: this.#userWidth + messageReserve(this.visible),
			messageFit: messageFit(this.visible),
			floors: this.floors,
		});

		const widths = { ...untrack(() => this.#widths), ...fits };
		for (const column of this.#userSized)
			widths[column] = Math.max(this.floors[column], widths[column]);

		this.#widths = widths;
	}

	#restore(): Promise<boolean> {
		const floors = untrack(() => this.floors);

		return loadUserWidths(this.view.repository(), floors).then(
			(stored) => {
				const restored = SIZED_COLUMNS.filter(
					(column) => column in stored && !this.#sizedSinceMount.has(column),
				);
				const widths = { ...this.#widths };
				for (const column of restored)
					widths[column] = stored[column] ?? widths[column];

				this.#widths = widths;
				this.#userSized = new Set([...this.#userSized, ...restored]);
				return true;
			},
			() => {
				showToast("Could not load the graph's column widths", "error");
				return false;
			},
		);
	}

	#store() {
		this.#restored = this.#restored.then((read) => read || this.#restore());
		void this.#restored.then((read) => {
			if (!read) {
				reportUnsaved();
				return;
			}

			const widths: Partial<ColumnWidths> = {};
			for (const column of this.#userSized)
				widths[column] = this.#widths[column];

			void saveUserWidths(this.view.repository(), widths).catch(reportUnsaved);
		});
	}
}

function reportUnsaved() {
	showToast("Could not save the graph's column widths", "error");
}
