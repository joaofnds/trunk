import { untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import {
	type RepoChanged,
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
	readonly onrefresh: () => void;
	readonly onserverreplaced: () => void;
	readonly readsAfter: (paths: readonly string[]) => readonly CoalescedTask[];
}

/** The changes the backend announces in a repository, told to those who show what
 *  each one leaves out of date. */
export class AnnouncedChanges implements RepositoryChanges {
	#listening = $state(false);
	#graphRevision = $state<number | undefined>();
	#waitingRefs = $state<number | undefined>();
	/** Whether a command made one of the changes `#everything` has yet to read. */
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
				invalidate: (event) => this.#invalidate(event),
			}),
		);
		$effect(() => this.#adoptWaitingRefs());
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
		this.#invalidate({ repo: this.view.repository(), paths: [] });
	}

	/** Reads everything again after a command the view itself ran. */
	commandCompleted(): void {
		this.#refreshAll(readAtOnce);
	}

	dispose(): void {
		this.#everything.dispose();
	}

	#refreshAll(start: StartRead): void {
		this.view.onrefresh();
		this.#rereads.start("operation", start);
		this.#rereads.start("graph", start);
		this.#rereads.start("worktree", start);
		this.#rereads.start("refs", start);
	}

	#invalidate(event: RepoChanged): void {
		const commandCompleted = event.command_completed ?? false;
		if (event.server_replaced) {
			this.#graphRevision = undefined;
			this.#waitingRefs = undefined;
			this.view.onserverreplaced();
		}

		if (event.refs_only && event.graph_revision !== undefined) {
			this.#waitingRefs = newest(this.#waitingRefs, event.graph_revision);
			return;
		}

		if (event.graph_revision === undefined) {
			this.#commandCompleted ||= commandCompleted;
			requestRepoChange(this.#everything, event);
		} else {
			const start = startAfter(commandCompleted);
			this.#graphRevision = newest(this.#graphRevision, event.graph_revision);
			this.#rereads.start("operation", start);
			this.#rereads.start("worktree", start);
			this.#rereads.start("refs", start);
		}

		for (const read of this.view.readsAfter(event.paths)) {
			requestRepoChange(read, event);
		}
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
