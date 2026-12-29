import { flushSync, onMount } from "svelte";
import { selectableCode } from "./code-selection.js";
import { CELL, linesOf, rowOf } from "./code-surface.js";

/** The rows holding the ends of a selection in a windowed list of code lines,
 *  which stay on the page while the window moves, since a selection whose end
 *  leaves the page loses it. Select All can reach only the lines on the page,
 *  so the code's first and last lines are there before it runs. Construct
 *  during component initialisation. */
export class HeldRows {
	#indexes = $state.raw<readonly number[]>([]);

	constructor(private readonly rows: () => HTMLElement | null) {
		onMount(() => {
			const follow = () => this.#follow();
			const selectAll = (event: Event) => this.#reachEnds(event);
			document.addEventListener("selectionchange", follow);
			document.addEventListener("selectstart", selectAll);

			return () => {
				document.removeEventListener("selectionchange", follow);
				document.removeEventListener("selectstart", selectAll);
			};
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

	/** Select All asks the body for its selection, and a press the text under it. */
	#reachEnds(event: Event): void {
		if (event.target !== document.body) return;

		const code = selectableCode(document);
		const rows = this.rows();
		if (!rows || !code?.surface.contains(rows)) return;

		const lines = linesOf(code);
		const holdsCode = (line: string | undefined) => line !== undefined;
		const first = lines.findIndex(holdsCode);
		if (first === -1) return;

		this.#indexes = [first, lines.findLastIndex(holdsCode)];
		flushSync();
	}

	#rowHolding(node: Node | null): number[] {
		const element = node instanceof Element ? node : node?.parentElement;
		const cell = element?.closest<HTMLElement>(CELL);

		return cell && this.rows()?.contains(cell) ? [rowOf(cell)] : [];
	}
}
