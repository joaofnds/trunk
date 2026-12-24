import { onMount } from "svelte";
import type { DiffLine, FileDiff } from "../command-replies.js";

interface FullFileSelectionView {
	/** The file on show. The selection drops when it is loaded again, since the
	 *  same places can then hold other lines. */
	file(): FileDiff;
	/** A shift-press stretched the selection to these lines. */
	onextend(path: string, lines: ReadonlySet<number>): void;
}

/** A run of a file's lines, by their places in the file's lines flattened out
 *  of its hunks. */
interface Run {
	readonly path: string;
	/** The line a shift-press measures from. */
	readonly anchor: number;
	readonly focus: number;
}

function linesOf(run: Run | null): Set<number> {
	if (run === null) return new Set();

	const start = Math.min(run.anchor, run.focus);
	const length = Math.abs(run.focus - run.anchor) + 1;
	return new Set(Array.from({ length }, (_, i) => start + i));
}

/** The one run of lines selected in a file shown whole, to comment on or list
 *  the history of. It starts and ends on lines the new file holds. Construct
 *  during component initialisation. */
export class FullFileSelection {
	#run = $derived.by((): Run | null => {
		this.view.file();
		return null;
	});
	#held = $state(false);

	readonly lines: ReadonlySet<number> = $derived(linesOf(this.#run));
	readonly #fileLines = $derived.by(() =>
		this.view.file().hunks.flatMap((hunk) => hunk.lines),
	);
	/** How many lines of the new file it covers. */
	readonly newLineCount = $derived.by(() => {
		if (this.#run === null) return 0;

		const anchor = this.#fileLines[this.#run.anchor]?.new_lineno;
		const focus = this.#fileLines[this.#run.focus]?.new_lineno;
		return anchor == null || focus == null ? 0 : Math.abs(focus - anchor) + 1;
	});

	constructor(private readonly view: FullFileSelectionView) {
		onMount(() => {
			window.addEventListener("mouseup", this.release);

			return () => {
				window.removeEventListener("mouseup", this.release);
				this.release();
			};
		});
	}

	get path(): string | null {
		return this.#run?.path ?? null;
	}

	/** Whether the press that is making the selection is still held. */
	get held(): boolean {
		return this.#held;
	}

	/** The selected lines themselves. */
	get content(): DiffLine[] {
		return Array.from(this.lines).map((index) => this.#fileLines[index]);
	}

	has(path: string, index: number): boolean {
		return this.path === path && this.lines.has(index);
	}

	/** Selects a line, or everything up to it with Shift. */
	select(path: string, index: number, event: MouseEvent): void {
		if (event.shiftKey && this.#run?.path === path) {
			this.#run = { ...this.#run, focus: index };
			this.view.onextend(path, this.lines);
			return;
		}

		this.#run = { path, anchor: index, focus: index };
	}

	/** Starts a drag from the line pressed with the mouse. */
	press(path: string, index: number, event: MouseEvent): void {
		// A drag crosses numbers and code that would select as text.
		event.preventDefault();
		document.getSelection()?.removeAllRanges();
		this.#held = true;

		this.select(path, index, event);
		document.addEventListener("mouseover", this.#follow);
	}

	release = (): void => {
		this.#held = false;
		document.removeEventListener("mouseover", this.#follow);
	};

	clear(): void {
		this.release();
		this.#run = null;
	}

	// WebKit's hover events from scrolling report no button mid-drag, so one
	// without a button is ignored and does not end the drag.
	readonly #follow = (event: MouseEvent): void => {
		if (event.buttons !== 1 || !(event.target instanceof Element)) return;

		const row = event.target.closest("[data-flat-index]");
		if (!(row instanceof HTMLElement) || this.#run === null) return;

		const index = Number(row.dataset.flatIndex);
		const inNewFile = this.#fileLines[index]?.new_lineno != null;
		if (row.dataset.linePath !== this.path || !inNewFile) return;

		this.#run = { ...this.#run, focus: index };
	};
}
