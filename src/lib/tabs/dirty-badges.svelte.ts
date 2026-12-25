import { onDestroy, untrack } from "svelte";
import { onAppEvent } from "../app-event.js";
import { CoalescedTask } from "../coalesced-task.js";
import { safeInvoke } from "../invoke.js";
import {
	type RepoChanged,
	requestRepoChange,
} from "../repo-change-subscription.js";
import type { Scheduler } from "../scheduler.js";
import type { TabState } from "./tab-states.svelte.js";

interface DirtyBadgesView {
	readonly scheduler: Scheduler;
	paths(): readonly string[];
	undrawn(path: string): TabState | undefined;
}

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

	async read(path: string): Promise<void> {
		if (!this.view.undrawn(path)) return;

		try {
			const dirty = await safeInvoke("is_worktree_dirty", { path });
			const tab = this.view.undrawn(path);
			if (tab) tab.dirty = dirty;
		} catch (error) {
			console.error("Looking for a repository's changes failed", error);
		}
	}

	#refresh(path: string): CoalescedTask {
		const known = this.#refreshes.get(path);
		if (known) return known;

		const refresh = new CoalescedTask(this.view.scheduler, () =>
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
