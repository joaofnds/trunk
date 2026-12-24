import { untrack } from "svelte";
import type { FileDiff } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { sameData } from "../same-data.js";
import { unstagedChangeOf } from "./local-changes.js";

interface UnstagedChangesView {
	repoPath(): string;
	/** The files to follow. */
	files(): readonly FileDiff[];
	/** Reads what moves with every write to the repository. */
	readWrites(): void;
}

/** What the working tree changes in each file it follows. A refresh keeps the
 *  last read until a newer one differs, so a write elsewhere in the repository
 *  changes nothing here. Construct during component initialisation. */
export class UnstagedChanges {
	#changes = $state.raw<ReadonlyMap<string, FileDiff | null>>(new Map());

	constructor(view: UnstagedChangesView) {
		$effect(() => {
			view.readWrites();
			const repo = view.repoPath();
			const paths = view.files().map(({ path }) => path);
			let current = true;
			untrack(() => this.#keepOnly(new Set(paths)));

			for (const path of paths) {
				unstagedChangeOf({ repo, path }).then(
					(change) => {
						if (current) this.#keep(path, change);
					},
					(error) => {
						if (current) {
							reportErrorToast(error, "Could not read the unstaged change");
						}
					},
				);
			}

			return () => {
				current = false;
			};
		});
	}

	/** Changes identity whenever what a followed file changes does. */
	get all(): ReadonlyMap<string, FileDiff | null> {
		return this.#changes;
	}

	#keep(path: string, change: FileDiff | null): void {
		if (sameData(this.#changes.get(path), change)) return;

		this.#changes = new Map(this.#changes).set(path, change);
	}

	#keepOnly(paths: ReadonlySet<string>): void {
		const kept = Array.from(this.#changes).filter(([path]) => paths.has(path));
		if (kept.length < this.#changes.size) this.#changes = new Map(kept);
	}
}
