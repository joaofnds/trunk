import { CoalescedTask } from "../coalesced-task.js";
import type { WhatChanged } from "../event-payloads.js";
import { safeInvoke } from "../invoke.js";
import { leavesWorktree } from "../repo-change-subscription.js";
import type { Scheduler } from "../scheduler.js";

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
		this.#treeCheck = new CoalescedTask(scheduler, () => this.#checkTree());
		this.#refCheck = new CoalescedTask(scheduler, () => this.#checkRefs());
	}

	check(): Promise<void> {
		return this.#treeCheck.run();
	}

	checkSoon(): void {
		this.#treeCheck.invalidate();
	}

	follow(change: WhatChanged): void {
		if (!leavesWorktree(change)) {
			this.checkSoon();
			return;
		}

		this.#refsPending = true;
		if (this.#tabActive) this.#refCheck.invalidate();
	}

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
