import { SvelteMap, SvelteSet } from "svelte/reactivity";
import type { ReviewId, Thread } from "../command-replies.js";
import { isSettled } from "./review-filter.js";

interface ReviewFoldsView {
	/** The review whose blocks fold. */
	reviewId(): ReviewId | null;
	/** The text the reader searches for, or "" while they do not. */
	query(): string;
}

interface Press {
	readonly settled: boolean;
	readonly folded: boolean;
}

/** Which commits and files of a review are folded, each by a key of its own. A
 *  block whose threads are all settled when it first shows starts folded, and
 *  one the reader settles stays open under them. A thread reopened there, or a
 *  new one, unfolds it, and a press on its bar holds only until such a change.
 *  A search opens every block and folds of its own, so clearing it brings the
 *  review back as it was folded. */
export class ReviewFolds {
	readonly #presses = new SvelteMap<string, Press>();
	// Not state, since it is written while the bars render, once a key.
	readonly #settledAtFirstSight = new Map<string, boolean>();
	readonly #foldedInSearch = $derived.by(() => {
		void this.view.query();
		return new SvelteSet<string>();
	});

	constructor(private readonly view: ReviewFoldsView) {}

	isFolded(key: string, threads: readonly Thread[]): boolean {
		if (this.view.query()) return this.#foldedInSearch.has(key);

		const settled = allSettled(threads);
		const press = this.#presses.get(key);
		if (press?.settled === settled) return press.folded;

		const settledFromTheStart = this.#wasSettledAtFirstSight(key, settled);
		return settled && settledFromTheStart;
	}

	toggle(key: string, threads: readonly Thread[]): void {
		if (this.view.query()) {
			if (!this.#foldedInSearch.delete(key)) this.#foldedInSearch.add(key);
			return;
		}

		this.#presses.set(key, {
			settled: allSettled(threads),
			folded: !this.isFolded(key, threads),
		});
	}

	#wasSettledAtFirstSight(key: string, settled: boolean): boolean {
		const sighting = `${this.view.reviewId()}:${key}`;
		const known = this.#settledAtFirstSight.get(sighting);
		if (known !== undefined) return known;

		this.#settledAtFirstSight.set(sighting, settled);
		return settled;
	}
}

function allSettled(threads: readonly Thread[]): boolean {
	return threads.length > 0 && threads.every(({ state }) => isSettled(state));
}
