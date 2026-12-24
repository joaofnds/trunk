import type { FileDiff } from "../command-replies.js";

/** The files of a diff the reader folded away, all open again once other files
 *  are loaded. */
export class CollapsedFiles {
	#paths: ReadonlySet<string> = $derived.by(() => {
		void this.files();
		return new Set<string>();
	});

	constructor(private readonly files: () => readonly FileDiff[]) {}

	get paths(): ReadonlySet<string> {
		return this.#paths;
	}

	toggle(path: string) {
		const next = new Set(this.#paths);
		if (!next.delete(path)) next.add(path);
		this.#paths = next;
	}
}
