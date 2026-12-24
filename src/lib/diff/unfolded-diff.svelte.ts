import type { FileDiff } from "../command-replies.js";
import { HunkContext } from "./hunk-context.svelte.js";
import type { HunkPlace } from "./line-selection.svelte.js";

interface UnfoldedDiffView {
	/** The file as it was loaded. */
	file(): FileDiff | null;
	/** Whether the reader can open up its hunks. */
	unfolds(): boolean;
	/** Reads the diff of a whole file, or undefined where the host cannot. */
	readWhole(): ((path: string) => Promise<FileDiff | null>) | undefined;
	/** Hears that a hunk on show is about to start `by` lines higher. */
	onshift(hunk: HunkPlace, by: number): void;
}

/** A diff's file with the unchanged lines the reader opened above its hunks.
 *  Construct during component initialisation. */
export class UnfoldedDiff {
	/** What is open in the file on show, dropped when the file is loaded again. */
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
