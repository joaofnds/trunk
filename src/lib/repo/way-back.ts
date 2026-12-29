import type { Place } from "./places.svelte.js";

const STEPS_KEPT = 100;

interface WayBackView {
	readonly here: () => Place;
	readonly goTo: (place: Place) => Promise<boolean>;
	readonly uncover: () => void;
	/** Answers whether nothing moved the window since this was asked. */
	readonly watchForMoves: () => () => boolean;
}

interface Step {
	readonly place: Place;
	readonly intoReview: boolean;
}

interface Undone {
	readonly place: Place;
	readonly uncovered: boolean;
}

export class WayBack {
	#behind: readonly Step[] = [];
	#ahead: readonly Undone[] = [];
	#trip = 0;
	#unmoved: () => boolean = () => true;

	constructor(private readonly view: WayBackView) {}

	leave({ intoReview = false } = {}): void {
		this.#trip += 1;
		this.#ahead = [];
		this.#remember({ place: this.view.here(), intoReview });
	}

	reviewClosed(): void {
		const opened = this.#behind.findLastIndex(({ intoReview }) => intoReview);
		const before = opened < 0 ? this.#behind : this.#behind.slice(0, opened);
		this.#behind = before.filter(({ place }) => place.review === null);
		this.#ahead = [];
	}

	back(): (() => void) | null {
		const place = this.view.here();
		const last = this.#behind.at(-1);
		if (coversSince(place, { last: last?.place })) {
			return () => this.#uncover(place);
		}

		return last === undefined ? null : () => void this.#returnTo(last, place);
	}

	forward(): (() => void) | null {
		const next = this.#ahead.at(-1);

		return next === undefined || !this.#unmoved()
			? null
			: () => void this.#goOnTo(next);
	}

	#uncover(place: Place): void {
		this.#ahead = [...this.#aheadOfHere(), { place, uncovered: true }];
		this.view.uncover();
		this.#unmoved = this.view.watchForMoves();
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

	async #arrive(place: Place): Promise<void> {
		const trip = ++this.#trip;
		this.#unmoved = () => true;
		const arrived = await this.view.goTo(place);
		if (trip !== this.#trip) return;

		if (arrived) this.#unmoved = this.view.watchForMoves();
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
