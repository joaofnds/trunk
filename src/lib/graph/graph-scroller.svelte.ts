import { onDestroy, tick, untrack } from "svelte";
import { ROW_HEIGHT } from "../chrome-heights.js";
import type { GraphPages } from "./graph-pages.svelte.js";
import {
	centredRowTop,
	openingScrollTop,
	type RowGeometry,
} from "./graph-scroll.js";
import { indexOfCommit, WipRow } from "./wip-row.js";

/** How many times a jump asks again for a page that did not land before it gives
 *  up. Above 1 so a page the stale-page guard dropped is asked for again against
 *  the rebuilt graph, low enough that a persistent failure stops quickly. */
const PAGE_ATTEMPT_BUDGET = 3;

export interface GraphList {
	scroller(): HTMLElement | undefined;
	reveal(index: number): void;
}

export interface GraphPlace {
	/** Null on the WIP row, which is always the first. */
	readonly oid: string | null;
	readonly index: number;
	readonly top: number;
}

interface GraphScrollerView {
	readonly pages: GraphPages;
	readonly list: () => GraphList | null;
	readonly mountedRow: (index: number) => Element | null;
}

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
			if (this.#opened || !view.list() || view.pages.rows.length === 0) return;

			this.#open();
		});
		onDestroy(() => {
			this.#mounted = false;
		});
	}

	watch(): () => boolean {
		const move = this.#moves;
		return () => move === this.#moves;
	}

	claim(): () => boolean {
		this.#moves += 1;
		return this.watch();
	}

	rowsPerPage(): number {
		const height = this.view.list()?.scroller()?.clientHeight ?? 0;
		return Math.max(1, Math.floor(height / this.rowHeight) - 1);
	}

	async toCommit(oid: string, isStillRequested: () => boolean): Promise<void> {
		const isLatest = this.claim();
		const isCurrent = () => this.#mounted && isLatest() && isStillRequested();
		if (!isCurrent()) return;

		const index = await this.#loadRow(oid, isCurrent);
		if (!isCurrent() || index < 0) return;

		const viewport = this.view.list()?.scroller();
		viewport?.scrollTo({
			top: centredRowTop(index, this.#geometry(viewport)),
			behavior: "smooth",
		});
	}

	async reveal(index: number, isCurrent: () => boolean): Promise<void> {
		await tick();
		if (!isCurrent()) return;

		const row = this.view.mountedRow(index);
		if (row) row.scrollIntoView({ block: "nearest" });
		else this.view.list()?.reveal(index);
	}

	place(): GraphPlace | null {
		const viewport = this.view.list()?.scroller();
		if (!viewport) return null;

		const top = viewport.scrollTop;
		const index = Math.floor(top / this.rowHeight);
		const row = this.view.pages.rows[index];
		if (row === undefined) return null;

		return { oid: row instanceof WipRow ? null : row.oid, index, top };
	}

	showPlace({ oid, index, top }: GraphPlace): void {
		this.claim();
		const found = this.#indexOf(oid);
		const moved = found < 0 ? 0 : found - index;

		this.view
			.list()
			?.scroller()
			?.scrollTo({ top: top + moved * this.rowHeight });
	}

	holdPlace(): (isCurrent: () => boolean) => Promise<void> {
		const viewport = this.view.list()?.scroller();
		const held = this.place();
		const isUnmoved = this.watch();

		return async (isCurrent) => {
			if (!viewport || held === null || held.top === 0) return;

			const newIndex = this.#indexOf(held.oid);
			if (newIndex < 0 || newIndex === held.index) return;

			await tick();
			if (!isCurrent() || !isUnmoved() || viewport.scrollTop !== held.top) {
				return;
			}

			this.showPlace(held);
		};
	}

	#indexOf(oid: string | null): number {
		return indexOfCommit(this.view.pages.rows, (commit) => commit.oid === oid);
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

	#open(): void {
		// The head chain rather than the head itself: a detached HEAD, mid-rebase or
		// on a checked-out commit, marks no row as the head, and looking for one
		// would page through the entire history.
		const index = indexOfCommit(
			this.view.pages.rows,
			(commit) => commit.in_head_chain,
		);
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
		const viewport = this.view.list()?.scroller();
		viewport?.scrollTo({
			top: openingScrollTop(index, this.#geometry(viewport)),
		});
	}
}
