import type { DiffLine } from "../../lib/command-replies.js";
import type {
	HunkLinePlace,
	HunkPlace,
	SelectedLines,
} from "../../lib/diff/line-selection.svelte.js";

/** The lines of one hunk the test selected, and every line pressed since. */
export class FakeSelectedLines implements SelectedLines {
	readonly pressed: HunkLinePlace[] = [];
	readonly lines: ReadonlySet<number>;
	readonly changes: readonly number[];
	readonly #hunk: HunkPlace;
	readonly #selects: (line: DiffLine) => boolean;

	/** `changes` are the selected lines that are changes, all of them when left
	 *  out. */
	constructor({
		hunk = { path: "src/main.ts", hunkIndex: 0 },
		lines = [],
		changes = lines,
		selects = () => true,
	}: {
		hunk?: HunkPlace;
		lines?: readonly number[];
		changes?: readonly number[];
		selects?: (line: DiffLine) => boolean;
	} = {}) {
		this.#hunk = hunk;
		this.lines = new Set(lines);
		this.changes = changes;
		this.#selects = selects;
	}

	isIn({ path, hunkIndex }: HunkPlace): boolean {
		return path === this.#hunk.path && hunkIndex === this.#hunk.hunkIndex;
	}

	has(place: HunkPlace, lineIndex: number): boolean {
		return this.isIn(place) && this.lines.has(lineIndex);
	}

	selects(line: DiffLine): boolean {
		return this.#selects(line);
	}

	async press(place: HunkLinePlace): Promise<void> {
		this.pressed.push(place);
	}

	async toggle(place: HunkLinePlace): Promise<void> {
		this.pressed.push(place);
	}
}
