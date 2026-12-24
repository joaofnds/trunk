import { fireEvent, render } from "@testing-library/svelte";
import { tick } from "svelte";
import type { DiffLine, FileDiff } from "../../lib/command-replies.js";
import {
	type HunkLinePlace,
	LineSelection,
} from "../../lib/diff/line-selection.svelte.js";
import ComponentScope from "./component-scope.svelte";

interface Press {
	readonly shift?: boolean;
	readonly hunk?: number;
}

/** One file's diff whose lines a test presses, without the panel around it. */
export class SelectableDiff {
	/** Whether each side of the change has a column of its own. */
	split = false;
	/** Which lines a press selects. */
	selects: (line: DiffLine) => boolean = () => true;
	/** Whether a comment is being written on lines of the diff. */
	commenting = false;
	/** Whether the comment being written takes the lines a shift-press adds. */
	stretches = false;
	/** Whether the user lets the comment being written close. */
	leavesComment: () => Promise<boolean> = async () => true;

	#file: FileDiff;
	#selection: LineSelection | undefined;
	readonly #rows: HTMLElement[] = [];
	readonly #view: ReturnType<typeof render>;

	constructor(file: FileDiff) {
		this.#file = $state.raw(file);
		this.#view = render(ComponentScope, {
			init: () => {
				this.#selection = new LineSelection({
					readLoaded: () => void this.#file,
					files: () => [this.#file],
					selects: (line) => this.selects(line),
					split: () => this.split,
					stretchComment: () => this.stretches,
					commenting: () => this.commenting,
					leaveComment: () => this.leavesComment(),
				});
			},
		});
	}

	get selection(): LineSelection {
		if (!this.#selection) throw new Error("the diff has not been drawn");

		return this.#selection;
	}

	/** The selected lines in the order the hunk shows them. */
	get lines(): readonly number[] {
		return Array.from(this.selection.lines).sort((a, b) => a - b);
	}

	/** Shows another version of the file in place of this one. */
	reload(file: FileDiff): void {
		this.#file = file;
	}

	/** Presses a line's number and holds it. */
	press(lineIndex: number, how: Press = {}): Promise<void> {
		return this.selection.press(
			this.#place(lineIndex, how.hunk),
			new MouseEvent("mousedown", { shiftKey: how.shift ?? false }),
		);
	}

	/** Moves the pointer onto a line. WebKit reports no `buttons` when a scroll
	 *  moves the line under the pointer instead. */
	async cross(
		lineIndex: number,
		{
			hunk,
			path = this.#file.path,
			buttons = 1,
		}: { hunk?: number; path?: string; buttons?: number } = {},
	): Promise<void> {
		const place = { ...this.#place(lineIndex, hunk), path };
		await fireEvent.mouseOver(this.#rowAt(place), { buttons });
	}

	async release(): Promise<void> {
		await fireEvent.mouseUp(window);
	}

	async click(lineIndex: number, how: Press = {}): Promise<void> {
		await this.press(lineIndex, how);
		await this.release();
	}

	async drag(from: number, to: number): Promise<void> {
		await this.press(from);
		await this.cross(to);
		await this.release();
	}

	/** Presses Enter or Space on a line's number. */
	toggle(lineIndex: number, how: Press = {}): Promise<void> {
		return this.selection.toggle(
			this.#place(lineIndex, how.hunk),
			new MouseEvent("click", { shiftKey: how.shift ?? false }),
		);
	}

	async dispose(): Promise<void> {
		this.#view.unmount();
		for (const row of this.#rows) row.remove();
		await tick();
	}

	#place(lineIndex: number, hunkIndex = 0): HunkLinePlace {
		const { path, hunks } = this.#file;
		return { path, hunkIndex, lineIndex, lines: hunks[hunkIndex].lines };
	}

	#rowAt({ path, hunkIndex, lineIndex }: HunkLinePlace): HTMLElement {
		const row = document.createElement("div");
		row.dataset.linePath = path;
		row.dataset.hunkIndex = String(hunkIndex);
		row.dataset.lineIndex = String(lineIndex);
		document.body.append(row);
		this.#rows.push(row);

		return row;
	}
}
