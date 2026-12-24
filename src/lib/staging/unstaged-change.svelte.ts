import { untrack } from "svelte";
import type { FileDiff } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { sameData } from "../same-data.js";
import { unstagedChangeOf } from "./local-changes.js";

interface UnstagedChangeView {
	repoPath(): string;
	/** The file to follow, or null while there is none. */
	path(): string | null;
	/** Reads what moves with every write to the repository. */
	readWrites(): void;
}

interface UnstagedRead {
	readonly path: string;
	readonly change: FileDiff | null;
}

/** What the working tree changes in the file it follows. A refresh keeps the
 *  last read until a newer one differs, so a write elsewhere in the repository
 *  changes nothing here. Construct during component initialisation. */
export class UnstagedChange {
	#last = $state.raw<UnstagedRead | null>(null);

	constructor(view: UnstagedChangeView) {
		$effect(() => {
			view.readWrites();
			const repo = view.repoPath();
			const path = view.path();
			untrack(() => this.#keepOnly(path));
			if (path === null) return;

			let current = true;
			unstagedChangeOf({ repo, path }).then(
				(change) => {
					if (current) this.#keep({ path, change });
				},
				(error) => {
					if (current) {
						reportErrorToast(error, "Could not read the unstaged change");
					}
				},
			);

			return () => {
				current = false;
			};
		});
	}

	/** Null until the first read of the file lands, and another object whenever
	 *  what the file changes does. */
	get last(): UnstagedRead | null {
		return this.#last;
	}

	#keep(read: UnstagedRead): void {
		if (!sameData(this.#last, read)) this.#last = read;
	}

	#keepOnly(path: string | null): void {
		if (this.#last?.path !== path) this.#last = null;
	}
}
