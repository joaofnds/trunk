import { untrack } from "svelte";

/** A view with a find bar. */
export interface Searchable {
	openFind(): void;
}

interface FindRequestView<View extends string> {
	/** The view on show, or null when it has nothing to search. */
	readonly shown: () => View | null;
	/** Whether the window's keys reach the views. */
	readonly active: () => boolean;
	/** The component that draws `view`, or null while its code still loads. */
	readonly searchable: (view: View) => Searchable | null;
}

/**
 * Opens the find bar of the view on show. A Find pressed before that view's code
 * has loaded opens it once it arrives, and is dropped when the user moves to
 * another view first.
 */
export class FindRequest<View extends string> {
	#waitsFor = $state<View | null>(null);

	constructor(private readonly view: FindRequestView<View>) {
		$effect(() => this.#openWaiting());
	}

	open() {
		this.#waitsFor = this.view.shown();
	}

	#openWaiting() {
		const waitsFor = this.#waitsFor;
		if (waitsFor === null) return;

		if (waitsFor !== this.view.shown() || !this.view.active()) {
			this.#waitsFor = null;
			return;
		}

		const searchable = this.view.searchable(waitsFor);
		if (searchable === null) return;

		this.#waitsFor = null;
		untrack(() => searchable.openFind());
	}
}
