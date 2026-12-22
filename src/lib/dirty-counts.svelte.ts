import { type CoalescedTask, createCoalescedTask } from "./coalesced-task.js";
import { safeInvoke } from "./invoke.js";
import type { Scheduler } from "./scheduler.js";
import type { WipStats } from "./types.js";
import { type UncommittedCounts, uncommittedCount } from "./wip-row.js";

type Counts = UncommittedCounts & WipStats;

interface DirtyCountsView {
	readonly scheduler: Scheduler;
	/** The repository on show, or null once its view is gone. */
	readonly repository: () => string | null;
	readonly onchange: (counts: UncommittedCounts) => void;
}

/** How many files the working tree changes, read with the repository and again
 *  each time `refresh` runs. */
export class DirtyCounts {
	readonly refresh: CoalescedTask;
	#counts = $state.raw<Counts>({
		staged: 0,
		unstaged: 0,
		conflicted: 0,
		modified: 0,
		new: 0,
		deleted: 0,
		renamed: 0,
		typechange: 0,
	});
	// A late answer must not replace a newer one: the graph's layout depends on
	// these counts, so a stale one would leave it wrong until the next change.
	#generation = 0;

	constructor(private readonly view: DirtyCountsView) {
		this.refresh = createCoalescedTask(view.scheduler, () => this.#read());
		$effect(() => {
			if (view.repository() !== null) void this.refresh.run();
		});
	}

	get total() {
		return uncommittedCount(this.#counts);
	}

	get byChange(): WipStats {
		return this.#counts;
	}

	async #read() {
		const path = this.view.repository();
		if (path === null) return;

		const generation = ++this.#generation;
		try {
			const counts = await safeInvoke<Counts>("get_dirty_counts", { path });
			if (generation !== this.#generation || path !== this.view.repository())
				return;

			this.#counts = counts;
			this.view.onchange(counts);
		} catch {
			// The counts already on show stay, and the next change reads them again.
		}
	}
}
