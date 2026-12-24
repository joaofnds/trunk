import type { DiffLine, FileDiff } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { gapAbove, gapsOf, prepend } from "./hunk-gaps.js";

const PAGE = 20;

interface HunkContextView {
	/** Reads the diff of the whole file, or null when it cannot be read. */
	read(path: string): Promise<FileDiff | null>;
	/** Hears that a hunk is about to start `by` lines higher. */
	onshift(hunkIndex: number, shift: { readonly by: number }): void;
}

/** The unchanged lines the reader opened above the hunks of a file. */
export class HunkContext {
	/** How many lines are open above each hunk. */
	#shown = $state.raw<readonly number[]>([]);
	#gaps: DiffLine[][] | null = null;
	/** The hunk the whole file is being read for. */
	#reading = $state<number | null>(null);

	/** The file with the open lines part of its hunks, or as it was loaded while
	 *  none are open. */
	readonly expanded: FileDiff = $derived.by(() => {
		if (!this.#shown.some(Boolean)) return this.file;

		return {
			...this.file,
			hunks: this.file.hunks.map((hunk, index) => {
				const count = this.offset(index);
				const gap = this.#gaps?.[index];
				return gap && count ? prepend(hunk, gap.slice(-count)) : hunk;
			}),
		};
	});

	constructor(
		readonly file: FileDiff,
		private readonly view: HunkContextView,
	) {}

	/** How far a line of hunk `index` moved down in it. */
	offset(index: number): number {
		return this.#shown[index] ?? 0;
	}

	controls(index: number) {
		const shown = this.offset(index);
		const inGap = this.#gaps?.[index].length ?? gapAbove(this.file, index);

		return {
			more: Math.min(PAGE, inGap - shown),
			shown,
			busy: this.#reading === index,
			disabled: this.#reading !== null,
		};
	}

	/** Opens the next lines above hunk `index`. */
	async reveal(index: number): Promise<void> {
		const { more, shown, disabled } = this.controls(index);
		if (!more || disabled) return;

		this.#gaps ??= await this.#readGaps(index);
		if (this.#gaps) {
			this.#show(index, {
				count: Math.min(shown + more, this.#gaps[index].length),
			});
		}
	}

	collapse(index: number): void {
		this.#show(index, { count: 0 });
	}

	async #readGaps(index: number): Promise<DiffLine[][] | null> {
		this.#reading = index;
		try {
			const whole = await this.view.read(this.file.path);
			if (!whole) return null;

			const gaps = gapsOf(this.file, { whole });
			if (gaps) return gaps;

			throw new Error(
				"The file no longer matches this diff. Reload it to show context.",
			);
		} catch (error) {
			reportErrorToast(error, "Could not load unchanged lines");
			return null;
		} finally {
			this.#reading = null;
		}
	}

	#show(index: number, { count }: { readonly count: number }): void {
		const next = Array.from(this.#shown);
		next[index] = count;
		this.view.onshift(index, { by: count - this.offset(index) });
		this.#shown = next;
	}
}
