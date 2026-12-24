import { errorMessage } from "../error-report.js";
import type { LineSpan } from "../files/shown-file.js";
import type {
	FileChange,
	FileHistories,
	HistoryScope,
} from "./file-history.js";

/** Where the read of a listed history stands. */
export type HistoryStatus =
	| { readonly status: "loading" }
	| { readonly status: "ready" }
	| { readonly status: "failed"; readonly message: string };

/** A history as far as it is read: the changes listed for the file, or for a
 *  run of its lines, newest first, and whether older ones follow them. */
export interface ListedHistory {
	readonly scope: HistoryScope;
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	readonly status: HistoryStatus;
}

const LOADING: HistoryStatus = { status: "loading" };
const NO_CHANGES: readonly FileChange[] = [];

/** How many pages past the first the history reads to reach the change it was
 *  opened for. The backend lists a commit's file from HEAD only within them. */
const PAGES_TO_REACH = 10;

/** The history on show, read page by page. A page read for one the reader has
 *  left is dropped. */
export class HistoryListing {
	readonly #histories: FileHistories;
	#listed = $state.raw<ListedHistory | null>(null);
	#reading: Promise<void> = Promise.resolve();

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

	/** The history listed, or null while none is. */
	get listed(): ListedHistory | null {
		return this.#listed;
	}

	get scope(): HistoryScope | null {
		return this.#listed?.scope ?? null;
	}

	get changes(): readonly FileChange[] {
		return this.#listed?.changes ?? NO_CHANGES;
	}

	get more(): boolean {
		return this.#listed?.more ?? false;
	}

	get status(): HistoryStatus | null {
		return this.#listed?.status ?? null;
	}

	lists(scope: HistoryScope): boolean {
		const listed = this.scope;
		return listed !== null && sameScope(scope, listed);
	}

	/** Where the change `commit` made stands among those listed, or -1. */
	indexOf(commit: string): number {
		return this.changes.findIndex((change) => change.commit === commit);
	}

	/** Lists the changes `scope` names from its commit back. */
	list(scope: HistoryScope): Promise<void> {
		return this.#read({
			scope,
			changes: NO_CHANGES,
			more: false,
			status: LOADING,
		});
	}

	/** Lists `scope`'s history, reading older pages until it lists `change`. */
	async listDownTo(scope: HistoryScope, change: string): Promise<void> {
		await this.list(scope);

		for (let page = 0; page < PAGES_TO_REACH; page++) {
			if (this.scope !== scope || this.status?.status !== "ready") return;
			if (!this.more || this.indexOf(change) >= 0) return;

			await this.loadOlder();
		}
	}

	/** Lists the changes older than the listed ones. */
	loadOlder(): Promise<void> {
		const listed = this.#listed;
		if (listed === null || !listed.more) return Promise.resolve();
		if (listed.status.status === "loading") return this.#reading;

		return this.#read(listed);
	}

	/** Shows a history listed before with the pages it held, and reads it again
	 *  only where it had not been read. */
	restore(listed: ListedHistory): Promise<void> {
		if (listed.status.status !== "ready") return this.list(listed.scope);

		this.#listed = listed;
		return Promise.resolve();
	}

	clear(): void {
		this.#listed = null;
	}

	#read(listed: ListedHistory): Promise<void> {
		this.#reading = this.#readPage(listed);
		return this.#reading;
	}

	/** Reads the page after the changes `listed` holds. */
	async #readPage(listed: ListedHistory): Promise<void> {
		const { scope, changes } = listed;
		const reading: ListedHistory = { ...listed, status: LOADING };
		this.#listed = reading;

		try {
			const page = await this.#histories.pageOf(scope, changes.length);
			if (this.#listed !== reading) return;

			this.#listed = {
				scope,
				changes: [...changes, ...page.changes],
				more: page.more,
				status: { status: "ready" },
			};
		} catch (e) {
			if (this.#listed !== reading) return;

			const message = errorMessage(e, "Could not read the file's history");
			this.#listed = { ...listed, status: { status: "failed", message } };
		}
	}
}

function sameScope(a: HistoryScope, b: HistoryScope): boolean {
	return (
		a.path === b.path && a.commit === b.commit && sameSpans(a.lines, b.lines)
	);
}

function sameSpans(a: LineSpan | undefined, b: LineSpan | undefined): boolean {
	if (a === undefined || b === undefined) return a === b;

	return a.first === b.first && a.last === b.last;
}
