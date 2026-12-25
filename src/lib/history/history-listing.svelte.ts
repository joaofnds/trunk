import type { LineSpan } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import type {
	FileChange,
	FileHistories,
	HistoryScope,
} from "./file-history.js";

export type HistoryStatus =
	| { readonly status: "loading" }
	| { readonly status: "ready" }
	| { readonly status: "failed"; readonly message: string };

export interface ListedHistory {
	readonly scope: HistoryScope;
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	readonly status: HistoryStatus;
}

const LOADING: HistoryStatus = { status: "loading" };
const NO_CHANGES: readonly FileChange[] = [];

/** The backend lists a commit's file from HEAD only when it is within this
 *  many pages. */
const PAGES_TO_REACH = 10;

export class HistoryListing {
	readonly #histories: FileHistories;
	#listed = $state.raw<ListedHistory | null>(null);
	#reading: Promise<void> = Promise.resolve();

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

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

	indexOf(commit: string): number {
		return this.changes.findIndex((change) => change.commit === commit);
	}

	list(scope: HistoryScope): Promise<void> {
		return this.#read({
			scope,
			changes: NO_CHANGES,
			more: false,
			status: LOADING,
		});
	}

	async listDownTo(scope: HistoryScope, change: string): Promise<void> {
		await this.list(scope);

		for (let page = 0; page < PAGES_TO_REACH; page++) {
			if (this.scope !== scope || this.status?.status !== "ready") return;

			if (!this.more || this.indexOf(change) >= 0) return;

			await this.loadOlder();
		}
	}

	loadOlder(): Promise<void> {
		const listed = this.#listed;
		if (listed === null || !listed.more) return Promise.resolve();

		if (listed.status.status === "loading") return this.#reading;

		return this.#read(listed);
	}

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
