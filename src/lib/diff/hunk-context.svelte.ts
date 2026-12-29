import type { DiffLine, FileDiff } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import { gapAbove, gapsOf, prepend } from "./hunk-gaps.js";

const PAGE = 20;
const FAILED = "Could not load unchanged lines";
const CHANGED =
	"The file no longer matches this diff. Reload it to show context.";

interface HunkContextView {
	read(path: FileKey): Promise<FileDiff | null>;
	onshift(hunkIndex: number, shift: { readonly by: number }): void;
}

export class HunkContext {
	#shown = $state.raw<readonly number[]>([]);
	#gaps: DiffLine[][] | null = null;
	#reading = $state<number | null>(null);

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

	offset(index: number): number {
		return this.#shown[index] ?? 0;
	}

	controls(index: number) {
		const shown = this.offset(index);
		const inGap = this.#gaps?.[index]?.length ?? gapAbove(this.file, index);

		return {
			more: Math.min(PAGE, inGap - shown),
			shown,
			busy: this.#reading === index,
			disabled: this.#reading !== null,
		};
	}

	async reveal(index: number): Promise<void> {
		const { more, shown, disabled } = this.controls(index);
		if (!more || disabled) return;

		this.#gaps ??= await this.#readGaps(index);
		const gap = this.#gaps?.[index];
		if (gap) this.#show(index, { count: Math.min(shown + more, gap.length) });
	}

	collapse(index: number): void {
		this.#show(index, { count: 0 });
	}

	async #readGaps(index: number): Promise<DiffLine[][] | null> {
		this.#reading = index;
		try {
			const whole = await this.view.read(fileKey(this.file));
			if (!whole) return null;

			const gaps = gapsOf(this.file, { whole });
			if (!gaps) reportErrorToast(new Error(CHANGED), FAILED);

			return gaps;
		} catch (error) {
			reportErrorToast(error, FAILED);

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
