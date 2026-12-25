import { SvelteMap } from "svelte/reactivity";
import { type UncommittedCounts, uncommittedCount } from "../graph/wip-row.js";
import { MergePicksStore } from "../merge/merge-picks.js";
import { RemoteState } from "../remote/remote-state.svelte.js";
import type { ReviewTone } from "../review/review-filter.js";
import {
	type RepositoryTab,
	repositoryPathKey,
} from "./repository-tabs.svelte.js";
import type { TabInfo } from "./tab-types.js";

/** How many review comments the toolbar counts, and the most urgent of each. */
export interface CommentCounts {
	readonly view: number;
	readonly total: number;
	readonly viewTone: ReviewTone | null;
	readonly totalTone: ReviewTone | null;
}

const NO_COMMENTS: CommentCounts = {
	view: 0,
	total: 0,
	viewTone: null,
	totalTone: null,
};

/** What the window keeps for a tab beside the repository view it draws, which
 *  is gone while the tab has none. */
export class TabState {
	readonly mergePicks = new MergePicksStore();
	/** The commit the tab's graph shows as HEAD, which the toolbar aims Undo at. */
	shownHead = $state<string | null>(null);
	/** Why the repository chosen on the welcome screen did not open. */
	openError = $state<string | null>(null);
	commentCounts = $state.raw(NO_COMMENTS);
	#dirty = $state(false);
	#recovery = $state.raw<{ readonly error: string | null } | null>(null);

	constructor(
		readonly remoteState: RemoteState,
		private readonly onunrecovered: (error: string) => void,
	) {}

	/** How reading back what the last run left unsaved ended, or null until it
	 *  has. */
	get recovery(): { readonly error: string | null } | null {
		return this.#recovery;
	}

	get dirty(): boolean {
		return this.#dirty;
	}

	counted(changes: UncommittedCounts): void {
		this.#dirty = uncommittedCount(changes) > 0;
	}

	/** Takes how reading back the last run's unsaved work ended, where `error`
	 *  says why some of it is not back. */
	recovered(error: string | null): void {
		this.#recovery = { error };
		if (error !== null) this.onunrecovered(error);
	}
}

interface TabStatesView {
	/** A tab's fetch of every remote finished. */
	onfetched(tabId: string): void;
	/** Work the last run left unsaved in a tab could not be read back. */
	onunrecovered(error: string): void;
}

export class TabStates {
	readonly #states = new SvelteMap<string, TabState>();
	/** Remote operations whose tab closed, by repository. */
	readonly #orphaned = new Map<string, RemoteState>();

	constructor(private readonly view: TabStatesView) {}

	/** Gives a tab a fresh state, which takes over the remote operation a closed
	 *  tab left running in the same repository. */
	create({ id, repoPath }: RepositoryTab): void {
		const remoteState = this.#adopt(repoPath) ?? this.#newRemoteState();

		this.#states.set(
			id,
			new TabState(remoteState, (error) => this.view.onunrecovered(error)),
		);
	}

	of(tabId: string): TabState {
		const state = this.#states.get(tabId);
		if (!state) throw new Error(`Missing state for tab ${tabId}`);

		return state;
	}

	/** Drops a tab's state, keeping a remote operation it still runs for the
	 *  next tab that opens its repository. */
	drop({ id, repoPath, repoName }: TabInfo): void {
		const remoteState = this.#states.get(id)?.remoteState;
		this.#states.delete(id);
		if (repoPath === null || !remoteState?.running) return;

		remoteState.tabClosed(repoName);
		this.#orphaned.set(repositoryPathKey(repoPath), remoteState);
	}

	/** Drops a tab's state along with any remote operation it runs. */
	forget(tabId: string): void {
		this.#states.delete(tabId);
	}

	/** Whether any tab runs a push, pull or fetch the user started. */
	get remoteBusy(): boolean {
		return Array.from(this.#states.values()).some(
			({ remoteState }) => remoteState.running !== null,
		);
	}

	#newRemoteState(): RemoteState {
		const remoteState = new RemoteState(() => {
			for (const [tabId, state] of this.#states) {
				if (state.remoteState === remoteState) this.view.onfetched(tabId);
			}
		});

		return remoteState;
	}

	#adopt(repoPath: string | null): RemoteState | null {
		if (repoPath === null) return null;

		const key = repositoryPathKey(repoPath);
		const running = this.#orphaned.get(key);
		this.#orphaned.delete(key);
		if (!running?.running) return null;

		running.tabReopened();

		return running;
	}
}
