import { onMount } from "svelte";
import type { DiffLine, FileDiff, Side } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import { isChange, splitSide } from "./diff-line.js";

export interface HunkPlace {
	readonly hunkIndex: number;
}

/** One line of a hunk as the reader sees it. The hunk's lines come with it,
 *  since the diff can reload before the press on the line is over. */
export interface HunkLinePlace extends HunkPlace {
	readonly lineIndex: number;
	readonly lines: readonly DiffLine[];
}

interface LineSelectionView {
	/** Reads what the selection's line numbers count in. The selection drops
	 *  when any of it changes, since the same numbers then name other lines. */
	readLoaded(): void;
	file(): FileDiff | null;
	selects(line: DiffLine): boolean;
	split(): boolean;
	/** Runs the comment being written on these lines to the pressed one, or
	 *  says it follows no selection to stretch. */
	stretchComment(place: HunkLinePlace): boolean;
	commenting(): boolean;
	leaveComment(): Promise<boolean>;
}

export type SelectedLines = Pick<
	LineSelection,
	"lines" | "changes" | "isIn" | "has" | "selects" | "press" | "toggle"
>;

interface Selected {
	readonly hunk: HunkPlace;
	readonly lines: ReadonlySet<number>;
	readonly anchor: number | null;
}

interface Drag {
	readonly path: string | undefined;
	readonly start: HunkLinePlace;
	readonly paint: "add" | "delete";
	readonly base: ReadonlySet<number>;
	/** The side of the split layout it stays on, so a removed line's drag never
	 *  paints the added lines beside it. */
	readonly side: Side | null;
}

const NO_LINES: ReadonlySet<number> = new Set();

export function linesBetween(
	from: number,
	to: number,
	lines: readonly DiffLine[],
	takes: (line: DiffLine) => boolean,
): Set<number> {
	const first = Math.min(from, to);
	const run = lines.slice(first, Math.max(from, to) + 1);

	return new Set(run.flatMap((line, i) => (takes(line) ? [first + i] : [])));
}

/** The lines selected in one hunk of a diff, to comment on, stage or list the
 *  history of. Construct during component initialisation. */
export class LineSelection {
	// Derived, since an effect clearing it would run only after everything
	// derived from it had read the old places against the new lines, past the
	// end of a hunk that shrank.
	#selected = $derived.by((): Selected | null => {
		this.view.readLoaded();
		return null;
	});
	#held = $state(false);
	#drag: Drag | null = null;

	/** The selected lines that are changes, since a comment's selection can hold
	 *  unchanged lines, which staging leaves alone. */
	readonly changes: readonly number[] = $derived.by(() => {
		const shown = this.shown?.lines ?? [];
		return Array.from(this.lines).filter((i) => shown[i] && isChange(shown[i]));
	});

	constructor(private readonly view: LineSelectionView) {
		onMount(() => {
			window.addEventListener("mouseup", this.release);

			return () => {
				window.removeEventListener("mouseup", this.release);
				this.release();
			};
		});
	}

	get lines(): ReadonlySet<number> {
		return this.#selected?.lines ?? NO_LINES;
	}

	get hunk(): HunkPlace | null {
		return this.#selected?.hunk ?? null;
	}

	get anchor(): number | null {
		return this.#selected?.anchor ?? null;
	}

	get held(): boolean {
		return this.#held;
	}

	get shown():
		| (HunkPlace & { file: FileDiff; lines: readonly DiffLine[] })
		| null {
		const hunk = this.hunk;
		const file = this.view.file();
		const lines = hunk && file?.hunks[hunk.hunkIndex]?.lines;

		return hunk && file && lines ? { ...hunk, file, lines } : null;
	}

	isIn(place: HunkPlace): boolean {
		return this.hunk?.hunkIndex === place.hunkIndex;
	}

	has(place: HunkPlace, lineIndex: number): boolean {
		return this.lines.has(lineIndex) && this.isIn(place);
	}

	selects(line: DiffLine): boolean {
		return this.view.selects(line);
	}

	replace(lines: ReadonlySet<number>): void {
		if (this.#selected) this.#selected = { ...this.#selected, lines };
	}

	shift(place: HunkPlace, by: number): void {
		if (this.#selected === null || !this.isIn(place)) return;

		this.release();
		const { hunk, lines, anchor } = this.#selected;
		this.#selected = {
			hunk,
			lines: new Set(
				Array.from(lines)
					.map((i) => i + by)
					.filter((i) => i >= 0),
			),
			anchor: anchor === null || anchor + by < 0 ? null : anchor + by,
		};
	}

	clear(): void {
		this.release();
		this.#selected = null;
	}

	async toggle(place: HunkLinePlace, event: MouseEvent): Promise<void> {
		if (!this.#selectsAt(place)) return;

		if (event.shiftKey && this.view.stretchComment(place)) return;

		if (this.view.commenting()) {
			const left = await this.#leaveComment();
			if (!left) return;
		}

		const { anchor, lines } = this;
		if (!this.isIn(place)) {
			this.#select(place, new Set([place.lineIndex]));
			return;
		}

		if (event.shiftKey && anchor !== null) {
			event.preventDefault();
			this.replace(this.#through(anchor, place));
			return;
		}

		const next = new Set(lines);
		if (!next.delete(place.lineIndex)) next.add(place.lineIndex);
		this.#select(place, next);
	}

	async press(place: HunkLinePlace, event: MouseEvent): Promise<void> {
		if (!this.#selectsAt(place)) return;

		// A drag crosses unchanged lines and gutters that would select as text.
		event.preventDefault();
		document.getSelection()?.removeAllRanges();
		this.#held = true;

		if (event.shiftKey && this.view.stretchComment(place)) return;

		if (this.view.commenting()) {
			const left = await this.#leaveComment();
			if (!left) return;
		}

		const { anchor, lines } = this;
		const same = this.isIn(place);
		if (event.shiftKey && same && anchor !== null) {
			this.replace(this.#through(anchor, place));
			return;
		}

		const line = itemAt(place.lines, place.lineIndex);
		this.#drag = {
			path: this.view.file()?.path,
			start: place,
			paint: same && lines.has(place.lineIndex) ? "delete" : "add",
			base: same ? lines : NO_LINES,
			side: this.view.split() ? splitSide(line) : null,
		};
		// Leaving the comment can outlast the press. A release it swallowed leaves
		// nothing to drag, and a listener added now would never come off.
		if (this.#held) document.addEventListener("mouseover", this.#follow);
		this.#paintTo(this.#drag, place.lineIndex);
	}

	release = (): void => {
		this.#held = false;
		document.removeEventListener("mouseover", this.#follow);
		if (!this.#drag) return;

		const anchor = this.#drag.start.lineIndex;
		this.#drag = null;
		if (this.#selected) this.#selected = { ...this.#selected, anchor };
	};

	// WebKit's hover events from scrolling report no button mid-drag, so one
	// without a button is ignored and does not end the drag.
	readonly #follow = (event: MouseEvent): void => {
		const drag = this.#drag;
		if (!drag || event.buttons !== 1 || !(event.target instanceof Element)) {
			return;
		}

		const row = event.target.closest("[data-line-index]");
		if (!(row instanceof HTMLElement)) return;

		const { hunkIndex, lineIndex } = row.dataset;
		if (
			this.view.file()?.path !== drag.path ||
			Number(hunkIndex) !== drag.start.hunkIndex ||
			Number(lineIndex) === this.anchor
		) {
			return;
		}

		this.#paintTo(drag, Number(lineIndex));
	};

	/** Says whether the press may go on. It may not once another file is on show,
	 *  whose lines the pressed one's place would name. */
	async #leaveComment(): Promise<boolean> {
		const path = this.view.file()?.path;
		const left = await this.view.leaveComment();

		return left && this.view.file()?.path === path;
	}

	#paintTo(drag: Drag, lineIndex: number): void {
		const { start, base, paint } = drag;
		const lines = new Set(base);
		const crossed = linesBetween(
			start.lineIndex,
			lineIndex,
			start.lines,
			(line) => this.#paints(drag, line),
		);
		for (const i of crossed) lines[paint](i);

		this.#select({ ...start, lineIndex }, lines);
	}

	/** An unchanged line draws on both sides of the split layout, so a drag from
	 *  either side takes it. */
	#paints({ side }: Drag, line: DiffLine): boolean {
		return (
			this.view.selects(line) &&
			(line.origin === "Context" || side === null || splitSide(line) === side)
		);
	}

	#select(
		{ hunkIndex, lineIndex }: HunkLinePlace,
		lines: ReadonlySet<number>,
	): void {
		this.#selected = { hunk: { hunkIndex }, lines, anchor: lineIndex };
	}

	#through(anchor: number, { lineIndex, lines }: HunkLinePlace): Set<number> {
		const run = linesBetween(anchor, lineIndex, lines, (line) =>
			this.view.selects(line),
		);
		return new Set([...this.lines, ...run]);
	}

	#selectsAt({ lines, lineIndex }: HunkLinePlace): boolean {
		const line = lines[lineIndex];
		return line !== undefined && this.view.selects(line);
	}
}
