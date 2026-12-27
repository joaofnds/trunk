import { untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import type { WhatChanged } from "../event-payloads.js";
import {
	readAtOnce,
	requestRepoChange,
	subscribeToRepoChanges,
} from "../repo-change-subscription.js";
import {
	type RepositoryChanges,
	type Stale,
	StaleReads,
	type StartRead,
} from "../repository-changes.js";
import type { Scheduler } from "../scheduler.js";

interface AnnouncedChangesView {
	readonly scheduler: Scheduler;
	readonly repository: () => string;
	readonly active: () => boolean;
	readonly windowFocused: () => boolean;
	readonly onlocalwork: () => void;
	readonly onserverreplaced: () => void;
	readonly readsAfter: (paths: readonly string[]) => readonly CoalescedTask[];
}

export class AnnouncedChanges implements RepositoryChanges {
	#listening = $state(false);
	#graphRevision = $state<number | undefined>();
	#waitingRefs = $state<number | undefined>();
	#commandCompleted = false;
	readonly #rereads = new StaleReads();
	readonly #everything: CoalescedTask;

	constructor(private readonly view: AnnouncedChangesView) {
		this.#everything = new CoalescedTask(view.scheduler, async () => {
			const start = startAfter(this.#commandCompleted);
			this.#commandCompleted = false;
			this.#refreshAll(start);
		});
		$effect(() =>
			subscribeToRepoChanges(view.repository(), {
				includeRefs: true,
				listenerSettled: () => {
					this.#listening = true;
				},
				invalidate: (change) => this.#invalidate(change),
			}),
		);
		$effect(() => this.#adoptWaitingRefs());
		this.#readAfterAbsence();
	}

	get listening(): boolean {
		return this.#listening;
	}

	get graphRevision(): number | undefined {
		return this.#graphRevision;
	}

	follow(stale: Stale, reread: (start: StartRead) => void): void {
		this.#rereads.follow(stale, reread);
	}

	missed(): void {
		this.#everything.invalidate();
		for (const read of this.view.readsAfter([])) read.invalidate();
	}

	dispose(): void {
		this.#everything.dispose();
	}

	#refreshAll(start: StartRead): void {
		this.view.onlocalwork();
		this.#rereads.start("operation", start);
		this.#rereads.start("graph", start);
		this.#rereads.start("worktree", start);
		this.#rereads.start("refs", start);
	}

	#invalidate(change: WhatChanged): void {
		switch (change.kind) {
			case "refs":
				if (!change.worktree_context_changed) {
					this.#waitingRefs = newest(this.#waitingRefs, change.revision);
					return;
				}

				this.#adopt(change.revision, startAfter(false));
				break;
			case "command":
				if (change.revision === null) {
					this.#commandCompleted = true;
					requestRepoChange(this.#everything, change);
				} else {
					this.#adopt(change.revision, readAtOnce);
				}
				break;
			case "server_replaced":
				this.#graphRevision = undefined;
				this.#waitingRefs = undefined;
				this.view.onserverreplaced();
				requestRepoChange(this.#everything, change);
				break;
			case "files":
			case "unscoped":
				requestRepoChange(this.#everything, change);
				break;
		}

		const paths = change.kind === "files" ? change.paths : [];
		for (const read of this.view.readsAfter(paths)) {
			requestRepoChange(read, change);
		}
	}

	#adopt(revision: number, start: StartRead): void {
		this.view.onlocalwork();
		this.#graphRevision = newest(this.#graphRevision, revision);
		this.#rereads.start("operation", start);
		this.#rereads.start("worktree", start);
		this.#rereads.start("refs", start);
	}

	/** The operating system can drop a report of a change, and a network drive may send
	 *  none, so what another program did shows at the latest once the user is back. */
	#readAfterAbsence(): void {
		let away = false;

		$effect(() => {
			if (!this.view.windowFocused()) {
				away = true;
				return;
			}

			if (!away || !this.view.active()) return;

			away = false;
			untrack(() => this.missed());
		});
	}

	#adoptWaitingRefs(): void {
		const revision = this.#waitingRefs;
		if (!this.view.active() || revision === undefined) return;

		untrack(() => {
			this.#graphRevision = newest(this.#graphRevision, revision);
			this.#waitingRefs = undefined;
			this.#rereads.start("refs", startAfter(false));
		});
	}
}

/** A change made outside the app can be one of many, so a read under way keeps the
 *  pause after it. A command is read as soon as that one ends. */
function startAfter(commandCompleted: boolean): StartRead {
	return commandCompleted ? readAtOnce : (read) => read.request();
}

function newest(held: number | undefined, received: number): number {
	return Math.max(held ?? 0, received);
}
