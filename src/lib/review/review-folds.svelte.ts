import { SvelteMap, SvelteSet } from "svelte/reactivity";
import type { ReviewId, Thread } from "../command-replies.js";
import { isSettled } from "./review-filter.js";

interface ReviewFoldsView {
	reviewId(): ReviewId | null;
	query(): string;
}

interface Press {
	readonly settled: boolean;
	readonly folded: boolean;
}

/** A block whose threads are all settled when it first shows starts folded,
 *  and one the reader settles stays open under them. A search folds of its
 *  own, so clearing it brings the review back as it was folded. */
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
		const place = this.#inReview(key);
		const press = this.#presses.get(place);
		if (press?.settled === settled) return press.folded;

		const settledFromTheStart = this.#wasSettledAtFirstSight(place, settled);
		return settled && settledFromTheStart;
	}

	toggle(key: string, threads: readonly Thread[]): void {
		if (this.view.query()) {
			if (!this.#foldedInSearch.delete(key)) this.#foldedInSearch.add(key);
			return;
		}

		this.#presses.set(this.#inReview(key), {
			settled: allSettled(threads),
			folded: !this.isFolded(key, threads),
		});
	}

	/** Two reviews can hold one commit, and each keeps its own folds. */
	#inReview(key: string): string {
		return `${this.view.reviewId()}:${key}`;
	}

	#wasSettledAtFirstSight(place: string, settled: boolean): boolean {
		const known = this.#settledAtFirstSight.get(place);
		if (known !== undefined) return known;

		this.#settledAtFirstSight.set(place, settled);
		return settled;
	}
}

function allSettled(threads: readonly Thread[]): boolean {
	return threads.length > 0 && threads.every(({ state }) => isSettled(state));
}
