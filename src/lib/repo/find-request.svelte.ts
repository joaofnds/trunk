import { untrack } from "svelte";

export interface Searchable {
	openFind(): void;
}

interface FindRequestView<View extends string> {
	readonly shown: () => View | null;
	readonly active: () => boolean;
	readonly searchable: (view: View) => Searchable | null;
}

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
