import type { FoundMatches } from "./literal-pattern.js";

/** What a find bar looks for and which of its matches it is on. */
export class FoundPlace<Match> {
	#query = $state("");
	#asked = $state(0);
	readonly #matches: FoundMatches<Match> = $derived.by(() =>
		this.#query ? this.matching(this.#query) : [],
	);
	// The matches can become fewer under the bar, when what it looks through
	// changes.
	readonly index = $derived.by(() =>
		Math.min(this.#asked, Math.max(0, this.total - 1)),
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

	get total(): number {
		return this.#matches.length;
	}

	readonly lookFor = (query: string): void => {
		this.#query = query;
		this.#asked = 0;
	};

	step(by: 1 | -1): void {
		if (this.total > 0) {
			this.#asked = (this.index + by + this.total) % this.total;
		}
	}
}
