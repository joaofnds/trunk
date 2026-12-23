import { onDestroy, tick, untrack } from "svelte";
import { ROW_HEIGHT } from "../chrome-heights.js";
import type { GraphCommit } from "../command-replies.js";
import type { GraphPages } from "./graph-pages.svelte.js";
import {
	centredRowTop,
	openingScrollTop,
	type RowGeometry,
} from "./graph-scroll.js";

/** How many times a jump asks again for a page that did not land before it gives
 *  up. Above 1 so a page the stale-page guard dropped is asked for again against
 *  the rebuilt graph, low enough that a persistent failure stops quickly. */
const PAGE_ATTEMPT_BUDGET = 3;

/** The virtual list, as far as scrolling it goes. */
export interface GraphList {
	/** Scrolls the least distance that shows the whole row. */
	reveal(index: number): void;
}

/** How far down the list is, by the row at its top, which other rows can come to
 *  stand above. */
export interface GraphPlace {
	readonly oid: string;
	readonly index: number;
	readonly top: number;
}

interface GraphScrollerView {
	readonly pages: GraphPages;
	/** The rows the list shows, the uncommitted changes included. */
	readonly rows: () => readonly GraphCommit[];
	readonly list: () => GraphList | null;
	/** The list's scroller, or null while the list is not mounted. */
	readonly viewport: () => HTMLElement | null;
	/** The mounted row at `index`, or null outside the rendered window. */
	readonly mountedRow: (index: number) => Element | null;
}

/** Moves the graph to a commit. Each move the user asks for replaces the one
 *  before it, so a jump still loading its page never undoes a later choice. */
export class GraphScroller {
	/** The height a row takes on screen. The browser snaps rows to device pixels
	 *  when zoomed, so this drifts from the styled height, and over thousands of
	 *  rows a drawing placed by the styled one would leave its rows behind. */
	rowHeight = $state(ROW_HEIGHT);

	#mounted = true;
	#moves = 0;
	#opened = false;

	constructor(private readonly view: GraphScrollerView) {
		$effect(() => {
			if (this.#opened || !view.list() || view.rows().length === 0) return;
			this.#open();
		});
		onDestroy(() => {
			this.#mounted = false;
		});
	}

	/** Answers whether the user has moved elsewhere since this call. */
	watch(): () => boolean {
		const move = this.#moves;
		return () => move === this.#moves;
	}

	/** Cancels every move still under way. */
	claim(): () => boolean {
		this.#moves += 1;
		return this.watch();
	}

	rowsPerPage(): number {
		const height = this.view.viewport()?.clientHeight ?? 0;
		return Math.max(1, Math.floor(height / this.rowHeight) - 1);
	}

	/** Centres the row of a commit, loading history until it is there. */
	async toCommit(
		oid: string,
		isStillRequested: () => boolean = () => true,
	): Promise<void> {
		const isLatest = this.claim();
		const isCurrent = () => this.#mounted && isLatest() && isStillRequested();
		if (!isCurrent()) return;

		const index = await this.#loadRow(oid, isCurrent);
		if (!isCurrent() || index < 0) return;

		const viewport = this.view.viewport();
		viewport?.scrollTo({
			top: centredRowTop(index, this.#geometry(viewport)),
			behavior: "smooth",
		});
	}

	/** Brings the row at `index` into view by the shortest way, once it is drawn. */
	async reveal(index: number, isCurrent: () => boolean): Promise<void> {
		await tick();
		if (!isCurrent()) return;

		const row = this.view.mountedRow(index);
		if (row) row.scrollIntoView({ block: "nearest" });
		else this.view.list()?.reveal(index);
	}

	/** Where the list is scrolled, or null while it has no rows. */
	place(): GraphPlace | null {
		const viewport = this.view.viewport();
		if (!viewport) return null;

		const top = viewport.scrollTop;
		const index = Math.floor(top / this.rowHeight);
		const oid = this.view.rows()[index]?.oid;

		return oid === undefined ? null : { oid, index, top };
	}

	/** Scrolls at once to where `place` was read, wherever its row is now. */
	showPlace({ oid, index, top }: GraphPlace): void {
		this.claim();
		const found = this.#indexOf(oid);
		const moved = found < 0 ? 0 : found - index;

		this.view.viewport()?.scrollTo({ top: top + moved * this.rowHeight });
	}

	/** Remembers the row at the top of the list. What it returns scrolls back to
	 *  that row when the rows changed under it, unless the user moved meanwhile. */
	holdPlace(): (isCurrent: () => boolean) => Promise<void> {
		const viewport = this.view.viewport();
		const held = this.place();
		const isUnmoved = this.watch();

		return async (isCurrent) => {
			if (!viewport || held === null || held.top === 0) return;

			const newIndex = this.#indexOf(held.oid);
			if (newIndex < 0 || newIndex === held.index) return;

			await tick();
			if (!isCurrent() || !isUnmoved() || viewport.scrollTop !== held.top)
				return;

			this.showPlace(held);
		};
	}

	#indexOf(oid: string): number {
		return this.view.rows().findIndex((row) => row.oid === oid);
	}

	#geometry(viewport: HTMLElement): RowGeometry {
		return {
			rowHeight: this.rowHeight,
			viewportHeight: viewport.clientHeight,
		};
	}

	async #loadRow(oid: string, isCurrent: () => boolean): Promise<number> {
		let index = this.#indexOf(oid);
		let attempts = 0;
		while (index < 0 && attempts < PAGE_ATTEMPT_BUDGET) {
			const page = this.view.pages.loadMore(oid);
			if (!page) return -1;

			const result = await page.result;
			if (!isCurrent()) return -1;

			await tick();
			if (!isCurrent()) return -1;

			index = this.#indexOf(oid);
			if (result === "failed" || result === "stale") attempts += 1;
			else if (page.through === oid) break;
		}

		return index;
	}

	/** Shows the checked-out commit once, loading pages until its row is there. */
	#open(): void {
		// The head chain rather than the head itself: a detached HEAD, mid-rebase or
		// on a checked-out commit, marks no row as the head, and looking for one
		// would page through the entire history.
		const index = this.view.rows().findIndex((row) => row.in_head_chain);
		const canLoad = index < 0 && untrack(() => this.view.pages.hasMore);
		if (canLoad) {
			untrack(() => void this.view.pages.loadNext());
			return;
		}

		this.#opened = true;
		if (index >= 0) void this.#openAt(index);
	}

	async #openAt(index: number): Promise<void> {
		await tick();
		const viewport = this.view.viewport();
		viewport?.scrollTo({
			top: openingScrollTop(index, this.#geometry(viewport)),
		});
	}
}
