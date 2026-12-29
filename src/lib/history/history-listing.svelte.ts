import type { LineSpan } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { failedWith, LOADING, READY, type ReadStatus } from "../read-status.js";
import type {
	FileChange,
	FileHistories,
	HistoryScope,
} from "./file-history.js";

export interface ListedHistory {
	readonly scope: HistoryScope;
	readonly changes: readonly FileChange[];
	readonly more: boolean;
	readonly status: ReadStatus;
}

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

	get status(): ReadStatus | null {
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

	/** Leaves the list on show as it is, for the caller to replace, and reads as
	 *  many changes as it holds. */
	async readAgain(scope: HistoryScope): Promise<ListedHistory> {
		const listed = this.#listed;
		if (listed?.status.status === "ready" && sameScope(scope, listed.scope)) {
			return listed;
		}

		const changes: FileChange[] = [];
		let more: boolean;
		do {
			const page = await this.#histories.pageOf(scope, changes.length);
			changes.push(...page.changes);
			more = page.more;
		} while (more && changes.length < (listed?.changes.length ?? 0));
		if (this.#listed !== listed) return this.readAgain(scope);

		return { scope, changes, more, status: READY };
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
				status: READY,
			};
		} catch (error) {
			if (this.#listed !== reading) return;

			const message = errorMessage(error, "Could not read the file's history");
			this.#listed = { ...listed, status: failedWith(message) };
		}
	}
}

function sameScope(one: HistoryScope, other: HistoryScope): boolean {
	return (
		one.path === other.path &&
		one.commit === other.commit &&
		sameSpans(one.lines, other.lines)
	);
}

function sameSpans(
	one: LineSpan | undefined,
	other: LineSpan | undefined,
): boolean {
	if (one === undefined || other === undefined) return one === other;

	return one.first === other.first && one.last === other.last;
}
