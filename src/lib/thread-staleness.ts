import { type CoalescedTask, createCoalescedTask } from "./coalesced-task.js";
import { safeInvoke } from "./invoke.js";
import type { RepoChanged } from "./repo-change-subscription.js";
import type { Scheduler } from "./scheduler.js";

/** Has the backend check, after the repository changes, whether its threads still
 *  sit on the code they were written on. */
export class ThreadStaleness {
	readonly #treeCheck: CoalescedTask;
	readonly #refCheck: CoalescedTask;
	#refsPending = false;
	#tabActive = true;
	#closed = false;

	constructor(
		private readonly repoPath: string,
		scheduler: Scheduler,
		private readonly onRefsChecked: () => void,
	) {
		this.#treeCheck = createCoalescedTask(scheduler, () => this.#checkTree());
		this.#refCheck = createCoalescedTask(scheduler, () => this.#checkRefs());
	}

	/** Checks now, for a change the user is waiting on. */
	check(): Promise<void> {
		return this.#treeCheck.run();
	}

	checkSoon(): void {
		this.#treeCheck.invalidate();
	}

	follow(change: RepoChanged): void {
		if (!change.refs_only) {
			this.checkSoon();
			return;
		}

		this.#refsPending = true;
		if (this.#tabActive) this.#refCheck.invalidate();
	}

	/** Moved refs wait for their tab to come back on screen. */
	setActive(active: boolean): void {
		this.#tabActive = active;
		if (active && this.#refsPending) this.#refCheck.invalidate();
	}

	close(): void {
		this.#closed = true;
		this.#treeCheck.dispose();
		this.#refCheck.dispose();
	}

	async #checkTree(): Promise<void> {
		await safeInvoke("refresh_thread_staleness", { path: this.repoPath });
	}

	async #checkRefs(): Promise<void> {
		if (!this.#tabActive || !this.#refsPending) return;

		this.#refsPending = false;
		try {
			await safeInvoke("refresh_thread_ref_staleness", { path: this.repoPath });
		} catch (error) {
			this.#refsPending = true;
			throw error;
		}

		if (this.#closed) return;

		if (!this.#tabActive) {
			this.#refsPending = true;
			return;
		}

		this.onRefsChecked();
	}
}
