import type { ReadingLine } from "./diff-row-lookup.js";
import type { FileHistoryVisit } from "./file-history-visit.svelte.js";
import type { FileVersion } from "./version-on-show.svelte.js";

/** The version and the diff on show, each with the line at its top. */
interface Place {
	readonly version: FileVersion | null;
	readonly versionLine: ReadingLine | null;
	readonly diff: string | null;
	readonly diffLine: ReadingLine | null;
}

interface LeftHistoryView {
	readonly history: () => FileHistoryVisit;
	/** The name of the diff on show. */
	readonly diff: () => string | null;
	readonly versionLine: () => ReadingLine | null;
	readonly diffLine: () => ReadingLine | null;
}

/** Where the reader stood when they went from a file's history to the graph, so
 *  going back returns them to the same line. */
export class LeftHistory {
	#place = $state.raw<Place | null>(null);
	#returning = $state(false);

	constructor(private readonly view: LeftHistoryView) {
		// The diff opens at the line it was left at only on the way back to it.
		$effect(() => {
			if (this.#place === null || this.#returning) return;
			if (view.history().canReturn || view.diff() === this.#place.diff) return;

			this.#place = null;
		});
	}

	/** The line the version on show opens at, when it is the one left. */
	get versionLine() {
		return this.#place !== null &&
			this.#place.version === this.view.history().version
			? this.#place.versionLine
			: null;
	}

	/** The line the diff on show opens at, when it is the one left. */
	get diffLine() {
		return this.#place !== null && this.#place.diff === this.view.diff()
			? this.#place.diffLine
			: null;
	}

	/** Leaves the history. `reopen` puts its diff back on the way back. */
	leave(reopen: () => Promise<void>) {
		const history = this.view.history();
		this.#place = {
			version: history.version,
			versionLine: this.view.versionLine(),
			diff: this.view.diff(),
			diffLine: this.view.diffLine(),
		};
		history.leave(reopen);
	}

	/** Whether the reader came from anywhere: a history they left for the graph,
	 *  or the diff under the version they read. */
	get canGoBack() {
		const history = this.view.history();

		return history.canReturn || history.version !== null;
	}

	goBack() {
		const history = this.view.history();
		if (history.canReturn) void this.#return(history);
		else void history.backToDiff();
	}

	async #return(history: FileHistoryVisit) {
		this.#returning = true;
		try {
			await history.returnToHistory();
		} finally {
			this.#returning = false;
		}
	}
}
