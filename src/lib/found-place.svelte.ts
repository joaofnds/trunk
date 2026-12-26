import type { FoundMatches } from "./literal-pattern.js";

/** What a find bar looks for and which of its matches it is on. */
export class FoundPlace<Match> {
	#query = $state("");
	#asked = $state.raw<{ readonly index: number }>({ index: 0 });
	readonly #matches: FoundMatches<Match> = $derived.by(() =>
		this.#query ? this.matching(this.#query) : [],
	);
	// The matches can become fewer under the bar, when what it looks through
	// changes.
	readonly index = $derived.by(() =>
		Math.min(this.#asked.index, Math.max(0, this.total - 1)),
	);
	readonly match: Match | undefined = $derived.by(() =>
		this.#matches.at(this.index),
	);

	constructor(
		private readonly matching: (query: string) => FoundMatches<Match>,
	) {}

	get query(): string {
		return this.#query;
	}

	/** Something new each time the user looks for a text or steps. An effect that shows
	 *  the match reads it, since a step onto a match that is alone leaves the match as it
	 *  was, and the user may have scrolled away from it. */
	get asked(): object {
		return this.#asked;
	}

	get total(): number {
		return this.#matches.length;
	}

	readonly lookFor = (query: string): void => {
		this.#query = query;
		this.#asked = { index: 0 };
	};

	step(by: 1 | -1): void {
		if (this.total > 0) {
			this.#asked = { index: (this.index + by + this.total) % this.total };
		}
	}
}
