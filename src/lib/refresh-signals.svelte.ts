import { untrack } from "svelte";
import { type CoalescedTask, createCoalescedTask } from "./coalesced-task.js";
import {
	type RepoChanged,
	requestRepoChange,
	subscribeToRepoChanges,
} from "./repo-change-subscription.js";
import type { Scheduler } from "./scheduler.js";

interface RefreshSignalsView {
	readonly scheduler: Scheduler;
	readonly repository: () => string;
	/** Whether the repository's tab is the one on screen. */
	readonly active: () => boolean;
	/** Told before every reader of the repository is asked to read again. */
	readonly onrefresh: () => void;
	/** Told that the graphs of a server that ended order nothing any more. */
	readonly onserverreplaced: () => void;
	/** The other reads a change to `paths` calls for. */
	readonly readsAfter: (paths: readonly string[]) => CoalescedTask[];
}

/**
 * Turns each change of the repository into a signal for the readers it
 * concerns, each a number that grows. A change made by a command of this window
 * is read at once, and one the watcher saw waits its turn. New refs wait until
 * the tab is on screen.
 */
export class RefreshSignals {
	#repository = $state(0);
	#graph = $state(0);
	#consumedGraph = $state(0);
	#worktree = $state(0);
	#sidebar = $state(0);
	#immediately = $state(false);
	#listening = $state(false);
	#graphRevision = $state<number | undefined>();
	#waitingRefs = $state<number | undefined>();
	readonly #everything: CoalescedTask;

	constructor(private readonly view: RefreshSignalsView) {
		this.#everything = createCoalescedTask(view.scheduler, async () =>
			this.refreshAll(),
		);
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

	get repository() {
		return this.#repository;
	}

	get graph() {
		return this.#graph;
	}

	/** The last graph signal the graph read again for. */
	get consumedGraph() {
		return this.#consumedGraph;
	}

	get worktree() {
		return this.#worktree;
	}

	get sidebar() {
		return this.#sidebar;
	}

	/** Whether the latest change came from a command of this window. */
	get immediately() {
		return this.#immediately;
	}

	/** Whether changes are heard. A read made before that can miss one. */
	get listening() {
		return this.#listening;
	}

	/** The newest graph the backend holds ready, when it said which. */
	get graphRevision() {
		return this.#graphRevision;
	}

	refreshAll() {
		this.view.onrefresh();
		this.#repository += 1;
		this.#graph += 1;
		this.#sidebar += 1;
	}

	consumeGraph(signal: number) {
		this.#consumedGraph = Math.max(this.#consumedGraph, signal);
	}

	dispose() {
		this.#everything.dispose();
	}

	#invalidate(event: RepoChanged) {
		this.#immediately = event.command_completed ?? false;
		if (event.server_replaced) {
			this.#graphRevision = undefined;
			this.#waitingRefs = undefined;
			this.view.onserverreplaced();
		}

		if (event.refs_only && event.graph_revision !== undefined) {
			this.#waitingRefs = newest(this.#waitingRefs, event.graph_revision);
			return;
		}

		if (event.graph_revision !== undefined) {
			this.#graphRevision = newest(this.#graphRevision, event.graph_revision);
			this.#repository += 1;
			this.#worktree += 1;
			this.#sidebar += 1;
		} else requestRepoChange(this.#everything, event);

		for (const read of this.view.readsAfter(event.paths))
			requestRepoChange(read, event);
	}

	#adoptWaitingRefs() {
		const revision = this.#waitingRefs;
		if (!this.view.active() || revision === undefined) return;

		untrack(() => {
			this.#graphRevision = newest(this.#graphRevision, revision);
			this.#waitingRefs = undefined;
			this.#sidebar += 1;
		});
	}
}

function newest(held: number | undefined, received: number): number {
	return Math.max(held ?? 0, received);
}
