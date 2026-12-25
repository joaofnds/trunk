import { onDestroy } from "svelte";
import type { CoalescedTask } from "./coalesced-task.js";

/** What a change leaves out of date in a repository's view. Reading the graph
 *  again reads the working tree with it, so `worktree` names only a graph the
 *  backend rebuilt without one. */
export type Stale = "graph" | "operation" | "refs" | "worktree";

/** Starts a read nobody waits for, as soon as the change behind it asks. */
export type StartRead = (read: CoalescedTask) => void;

type Reread = (start: StartRead) => void;

export interface RepositoryChanges {
	/** Whether the view hears changes yet. One made before then goes unheard. */
	readonly listening: boolean;
	/** The newest graph the backend holds, or undefined while it named none. */
	readonly graphRevision: number | undefined;
	/** Has `reread` hear every change that leaves `stale` out of date. Call during
	 *  component initialisation. */
	follow(stale: Stale, reread: Reread): void;
}

/** Those who read something again when a change leaves it out of date. */
export class StaleReads {
	readonly #rereads = new Map<Stale, Set<Reread>>();

	follow(stale: Stale, reread: Reread): void {
		const rereads = this.#rereads.get(stale) ?? new Set();
		this.#rereads.set(stale, rereads.add(reread));
		onDestroy(() => rereads.delete(reread));
	}

	start(stale: Stale, start: StartRead): void {
		for (const reread of this.#rereads.get(stale) ?? []) reread(start);
	}
}
