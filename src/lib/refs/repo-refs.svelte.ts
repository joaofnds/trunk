import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { BranchName } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/no-connection.js";
import type { RepositoryChanges } from "../repository-changes.js";
import type { Scheduler } from "../scheduler.js";
import { NO_REFS, type RefList, refListOf } from "./ref-list.js";

export class RepoRefs {
	readonly #path: string;
	readonly #reading: CoalescedTask;
	#list = $state.raw<RefList | null>(null);
	#loading = $state(false);
	#closed = false;

	constructor(path: string, scheduler: Scheduler, changes: RepositoryChanges) {
		this.#path = path;
		this.#reading = new CoalescedTask(scheduler, () => this.#read());
		onDestroy(() => {
			this.#closed = true;
			this.#reading.dispose();
		});

		void this.#reading.run();
		changes.follow("refs", (start) => start(this.#reading));
	}

	get list(): RefList {
		return this.#list ?? NO_REFS;
	}

	/** Null while HEAD is detached or the refs are unread. */
	get headBranch(): BranchName | null {
		return this.list.headBranch;
	}

	get known(): boolean {
		return this.#list !== null;
	}

	get loading(): boolean {
		return this.#loading;
	}

	async #read(): Promise<void> {
		this.#loading = true;
		try {
			const refs = await safeInvoke("list_refs", { path: this.#path });
			if (this.#closed) return;

			this.#list = refListOf(refs);
		} catch (error) {
			if (this.#closed || this.known || failedForNoConnection(error)) return;

			reportErrorToast(error, "Could not read the branches");
		} finally {
			this.#loading = false;
		}
	}
}
