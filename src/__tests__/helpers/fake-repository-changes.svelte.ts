import { tick } from "svelte";
import { readAtOnce } from "../../lib/repo-change-subscription.js";
import {
	type RepositoryChanges,
	type Stale,
	StaleReads,
	type StartRead,
} from "../../lib/repository-changes.js";

/** The changes of a repository in which only what a test says happens. */
export class FakeRepositoryChanges implements RepositoryChanges {
	listening = $state(true);
	graphRevision = $state<number | undefined>();
	readonly #rereads = new StaleReads();

	follow(stale: Stale, reread: (start: StartRead) => void): void {
		this.#rereads.follow(stale, reread);
	}

	missed(): void {
		for (const stale of ["operation", "graph", "worktree", "refs"] as const) {
			this.#rereads.start(stale, (read) => read.request());
		}
	}

	/** Something outside the app leaves `stale` out of date. */
	async change(stale: Stale): Promise<void> {
		this.#rereads.start(stale, (read) => read.request());
		await tick();
	}

	/** A command the user ran leaves `stale` out of date. */
	async complete(stale: Stale): Promise<void> {
		this.#rereads.start(stale, readAtOnce);
		await tick();
	}

	/** The backend rebuilt the graph by itself. */
	async publish(revision: number): Promise<void> {
		this.graphRevision = revision;
		await tick();
	}
}
