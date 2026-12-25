import type { FileDiff } from "../command-replies.js";
import { HunkContext } from "./hunk-context.svelte.js";
import type { HunkPlace } from "./line-selection.svelte.js";

interface UnfoldedDiffView {
	file(): FileDiff | null;
	unfolds(): boolean;
	readWhole(): ((path: string) => Promise<FileDiff | null>) | undefined;
	onshift(hunk: HunkPlace, by: number): void;
}

/** A diff's file with the unchanged lines the reader opened above its hunks.
 *  Construct during component initialisation. */
export class UnfoldedDiff {
	readonly context: HunkContext | undefined = $derived.by(() => {
		const file = this.view.unfolds() ? this.view.file() : null;
		const read = this.view.readWhole();
		if (!file || !read) return undefined;

		const context: HunkContext = new HunkContext(file, {
			read,
			onshift: (hunkIndex, { by }) => {
				if (this.context === context) {
					this.view.onshift({ path: file.path, hunkIndex }, by);
				}
			},
		});
		return context;
	});

	readonly file: FileDiff | null = $derived.by(
		() => this.context?.expanded ?? this.view.file(),
	);

	constructor(private readonly view: UnfoldedDiffView) {}
}
