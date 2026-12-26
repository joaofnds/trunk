import type { FileDiff } from "../command-replies.js";
import type { FileKey } from "../files/file-status.js";
import { HunkContext } from "./hunk-context.svelte.js";
import type { HunkPlace } from "./line-selection.svelte.js";

interface UnfoldedDiffView {
	file(): FileDiff | null;
	unfolds(): boolean;
	fullFile(path: FileKey): Promise<FileDiff | null>;
	onshift(hunk: HunkPlace, by: number): void;
}

/** A diff's file with the unchanged lines the reader opened above its hunks.
 *  Construct during component initialisation. */
export class UnfoldedDiff {
	readonly context: HunkContext | undefined = $derived.by(() => {
		const file = this.view.unfolds() ? this.view.file() : null;
		if (!file) return undefined;

		const context: HunkContext = new HunkContext(file, {
			read: (path) => this.view.fullFile(path),
			onshift: (hunkIndex, { by }) => {
				if (this.context === context) {
					this.view.onshift({ hunkIndex }, by);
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
