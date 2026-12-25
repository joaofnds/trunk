import { onMount } from "svelte";
import { CELL, rowOf } from "./code-copy.js";

/** The rows holding the ends of a selection in a windowed list of code lines,
 *  which stay on the page while the window moves, since a selection whose end
 *  leaves the page loses it. Construct during component initialisation. */
export class HeldRows {
	#indexes = $state.raw<readonly number[]>([]);

	constructor(private readonly rows: () => HTMLElement | null) {
		onMount(() => {
			const follow = () => this.#follow();
			document.addEventListener("selectionchange", follow);
			return () => document.removeEventListener("selectionchange", follow);
		});
	}

	get indexes(): readonly number[] {
		return this.#indexes;
	}

	#follow(): void {
		const selection = document.getSelection();
		const ends =
			selection && !selection.isCollapsed
				? [selection.anchorNode, selection.focusNode].flatMap((end) =>
						this.#rowHolding(end),
					)
				: [];
		const unmoved =
			ends.length === this.#indexes.length &&
			ends.every((row, i) => row === this.#indexes[i]);
		if (!unmoved) this.#indexes = ends;
	}

	#rowHolding(node: Node | null): number[] {
		const element = node instanceof Element ? node : node?.parentElement;
		const cell = element?.closest<HTMLElement>(CELL);
		return cell && this.rows()?.contains(cell) ? [rowOf(cell)] : [];
	}
}
