import { onDestroy } from "svelte";
import type { CoalescedTask } from "./coalesced-task.js";

export type Stale = "graph" | "operation" | "refs" | "worktree";

export type StartRead = (read: CoalescedTask) => void;

type Reread = (start: StartRead) => void;

export interface RepositoryChanges {
	readonly listening: boolean;
	readonly graphRevision: number | undefined;
	/** Has `reread` hear every change that leaves `stale` out of date. Call during
	 *  component initialisation. */
	follow(stale: Stale, reread: Reread): void;
	missed(): void;
}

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
