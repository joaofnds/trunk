import type { Place } from "./places.svelte.js";

/** How many places the reader can go back through. */
const STEPS_KEPT = 100;

interface WayBackView {
	/** Where the reader is. */
	readonly here: () => Place;
	/** Shows `place` as it was left, and answers whether it is on show. */
	readonly goTo: (place: Place) => Promise<boolean>;
	/** Closes what covers the place the reader is in. */
	readonly uncover: () => void;
	/** Answers whether nothing moved the window since this was asked. */
	readonly watch: () => () => boolean;
}

/** A place the reader went on from. */
interface Step {
	readonly place: Place;
	/** Whether the reader opened the review from here. */
	readonly intoReview: boolean;
}

/** A place the reader went back from. */
interface Undone {
	readonly place: Place;
	/** Whether going back only closed what covered the place under it, which
	 *  left no step behind. */
	readonly uncovered: boolean;
}

/** The way back through the places the reader followed a link, a list or the
 *  toolbar from, latest first, and forward again. What covers a place closes
 *  before the reader leaves the place. */
export class WayBack {
	#behind: readonly Step[] = [];
	#ahead: readonly Undone[] = [];
	#trip = 0;
	/** Whether the reader is still where going back took them, which is the only
	 *  place the way forward starts from. */
	#unmoved: () => boolean = () => true;

	constructor(private readonly view: WayBackView) {}

	/** Hears that the reader is about to go somewhere else. */
	leave({ intoReview = false } = {}): void {
		this.#trip += 1;
		this.#ahead = [];
		this.#remember({ place: this.view.here(), intoReview });
	}

	/** Hears that the reader closed the review, which nothing leads back to from
	 *  then on. */
	reviewClosed(): void {
		const opened = this.#behind.findLastIndex(({ intoReview }) => intoReview);
		const before = opened < 0 ? this.#behind : this.#behind.slice(0, opened);
		this.#behind = before.filter(({ place }) => place.review === null);
		this.#ahead = [];
	}

	/** Undoes the latest step, or answers null where there is none. */
	back(): (() => void) | null {
		const place = this.view.here();
		const last = this.#behind.at(-1);
		if (coversSince(place, { last: last?.place })) {
			return () => this.#uncover(place);
		}

		return last === undefined ? null : () => void this.#returnTo(last, place);
	}

	/** Takes again the step last undone, or answers null where there is none. */
	forward(): (() => void) | null {
		const next = this.#ahead.at(-1);

		return next === undefined || !this.#unmoved()
			? null
			: () => void this.#goOnTo(next);
	}

	#uncover(place: Place): void {
		this.#ahead = [...this.#aheadOfHere(), { place, uncovered: true }];
		this.view.uncover();
		this.#unmoved = this.view.watch();
	}

	async #returnTo(last: Step, place: Place): Promise<void> {
		this.#behind = this.#behind.slice(0, -1);
		this.#ahead = [...this.#aheadOfHere(), { place, uncovered: false }];
		await this.#arrive(last.place);
	}

	async #goOnTo(next: Undone): Promise<void> {
		this.#ahead = this.#ahead.slice(0, -1);
		if (!next.uncovered) {
			const place = this.view.here();
			const intoReview = place.review === null && next.place.review !== null;
			this.#remember({ place, intoReview });
		}
		await this.#arrive(next.place);
	}

	/** Goes to `place`, and drops the way forward where the reader went elsewhere
	 *  before it was on show. */
	async #arrive(place: Place): Promise<void> {
		const trip = ++this.#trip;
		this.#unmoved = () => true;
		const arrived = await this.view.goTo(place);
		if (trip !== this.#trip) return;

		if (arrived) this.#unmoved = this.view.watch();
		else this.#ahead = [];
	}

	#aheadOfHere(): readonly Undone[] {
		return this.#unmoved() ? this.#ahead : [];
	}

	#remember(step: Step): void {
		this.#behind = [...this.#behind, step].slice(-STEPS_KEPT);
	}
}

/** Whether what covers `here` opened after the reader left `last`. A diff stays
 *  open from one commit to the next, so one that already covered `last` came
 *  along, while a version of a file never outlasts a step. */
function coversSince(
	here: Place,
	{ last }: { readonly last: Place | undefined },
): boolean {
	if (here.cover === null || here.review === "panel") return false;
	if (here.cover === "version" || last === undefined) return true;
	if (here.review === "code") return last.review !== "code";

	return last.cover !== here.cover;
}
