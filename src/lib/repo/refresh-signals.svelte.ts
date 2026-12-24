import { untrack } from "svelte";
import { CoalescedTask } from "../coalesced-task.js";
import {
	type RepoChanged,
	requestRepoChange,
	subscribeToRepoChanges,
} from "../repo-change-subscription.js";
import type { Scheduler } from "../scheduler.js";

interface RefreshSignalsView {
	readonly scheduler: Scheduler;
	readonly repository: () => string;
	readonly active: () => boolean;
	readonly onrefresh: () => void;
	readonly onserverreplaced: () => void;
	readonly readsAfter: (paths: readonly string[]) => readonly CoalescedTask[];
}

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
		this.#everything = new CoalescedTask(view.scheduler, async () =>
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

	get consumedGraph() {
		return this.#consumedGraph;
	}

	get worktree() {
		return this.#worktree;
	}

	get sidebar() {
		return this.#sidebar;
	}

	get immediately() {
		return this.#immediately;
	}

	get listening() {
		return this.#listening;
	}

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

		if (event.graph_revision === undefined) {
			requestRepoChange(this.#everything, event);
		} else {
			this.#graphRevision = newest(this.#graphRevision, event.graph_revision);
			this.#repository += 1;
			this.#worktree += 1;
			this.#sidebar += 1;
		}

		for (const read of this.view.readsAfter(event.paths)) {
			requestRepoChange(read, event);
		}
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
