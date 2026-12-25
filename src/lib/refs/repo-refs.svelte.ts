import { onDestroy } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { BranchName } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { failedForNoConnection } from "../machines/no-connection.js";
import type { RepositoryChanges } from "../repository-changes.js";
import type { Scheduler } from "../scheduler.js";
import { NO_REFS, type RefList, refListOf } from "./ref-list.js";

/** A repository's refs, read again as they change. */
export class RepoRefs {
	readonly #path: string;
	readonly #reading: CoalescedTask;
	#list = $state.raw<RefList | null>(null);
	#loading = $state(false);
	#closed = false;

	/** The branch checked out, or null while HEAD is detached or the refs are
	 *  unread. */
	readonly headBranch: BranchName | null = $derived.by(() => {
		const head = this.list.local.find(({ isHead }) => isHead);

		return head?.shown ?? null;
	});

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

	/** Whether the refs have been read at least once. */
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
		} catch (e) {
			// The refs read last stay: a read that fails says nothing about them.
			if (this.#closed || this.known || failedForNoConnection(e)) return;

			reportErrorToast(e, "Could not read the branches");
		} finally {
			this.#loading = false;
		}
	}
}
