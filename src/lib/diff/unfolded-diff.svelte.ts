import type { FileDiff } from "../command-replies.js";
import { HunkContext } from "./hunk-context.svelte.js";
import type { HunkPlace } from "./line-selection.svelte.js";

interface UnfoldedDiffView {
	/** The files as they were loaded. */
	files(): readonly FileDiff[];
	/** The file whose hunks the reader can open up, or null when none can be. */
	unfolds(): FileDiff | null;
	/** Reads the diff of a whole file, or undefined where the host cannot. */
	readWhole(): ((path: string) => Promise<FileDiff | null>) | undefined;
	/** Hears that a hunk on show is about to start `by` lines higher. */
	onshift(hunk: HunkPlace, by: number): void;
}

/** A diff's files with the unchanged lines the reader opened above their hunks.
 *  Construct during component initialisation. */
export class UnfoldedDiff {
	/** What is open in the file on show, dropped when the file is loaded again. */
	readonly context: HunkContext | undefined = $derived.by(() => {
		const file = this.view.unfolds();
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

	readonly files: readonly FileDiff[] = $derived.by(() => {
		const context = this.context;
		const files = this.view.files();
		if (!context || context.expanded === context.file) return files;

		return files.map((file) =>
			file === context.file ? context.expanded : file,
		);
	});

	constructor(private readonly view: UnfoldedDiffView) {}
}
