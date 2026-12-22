import { onDestroy, untrack } from "svelte";
import { onAppEvent } from "./app-event.js";
import { type CoalescedTask, createCoalescedTask } from "./coalesced-task.js";
import { safeInvoke } from "./invoke.js";
import {
	type RepoChanged,
	requestRepoChange,
} from "./repo-change-subscription.js";
import type { Scheduler } from "./scheduler.js";
import type { TabInfo } from "./tab-types.js";
import { type UncommittedCounts, uncommittedCount } from "./wip-row.js";

interface DirtyBadgesView {
	readonly scheduler: Scheduler;
	/** Every repository a tab shows. */
	paths(): readonly string[];
	/** The tab on a repository whose view is not drawn, so nothing else counts
	 *  its changes. */
	undrawn(path: string): TabInfo | undefined;
}

export function markDirty(tab: TabInfo, counts: UncommittedCounts): void {
	tab.dirty = uncommittedCount(counts) > 0;
}

/** Keeps the dirty mark of each tab whose repository view is not drawn.
 *  Construct during component initialisation. */
export class DirtyBadges {
	readonly #refreshes = new Map<string, CoalescedTask>();

	constructor(private readonly view: DirtyBadgesView) {
		onAppEvent<RepoChanged>("repo-changed", (event) => {
			if (event.refs_only || !view.undrawn(event.repo)) return;

			requestRepoChange(this.#refresh(event.repo), event);
		});
		$effect(() => {
			const live = new Set(view.paths());
			untrack(() => this.#keepOnly(live));
		});
		onDestroy(() => this.#keepOnly(new Set()));
	}

	/** Counts a repository's changes for its tab's mark, which stays as it was
	 *  when they cannot be counted. */
	async read(path: string): Promise<void> {
		if (!this.view.undrawn(path)) return;

		try {
			const counts = await safeInvoke("get_dirty_counts", { path });
			const tab = this.view.undrawn(path);
			if (tab) markDirty(tab, counts);
		} catch (error) {
			console.error("Counting a repository's changes failed", error);
		}
	}

	#refresh(path: string): CoalescedTask {
		const known = this.#refreshes.get(path);
		if (known) return known;

		const refresh = createCoalescedTask(this.view.scheduler, () =>
			this.read(path),
		);
		this.#refreshes.set(path, refresh);

		return refresh;
	}

	#keepOnly(live: ReadonlySet<string>): void {
		for (const [path, refresh] of this.#refreshes) {
			if (live.has(path)) continue;

			refresh.dispose();
			this.#refreshes.delete(path);
		}
	}
}
