import { onDestroy, onMount, untrack } from "svelte";
import { closeFailed, forgetGroup, reopenGroup } from "./closed-groups.js";
import {
	closeKeepingGroups,
	closeWholeGroup,
	FailedGroupTabs,
} from "./closing-tabs.js";
import { DirtyBadges } from "./dirty-badges.svelte.js";
import { errorMessage } from "./error-report.js";
import { mergeDraftBlocker } from "./merge-picks.js";
import {
	activeAfterClose,
	activeAfterFold,
	firstShownBesides,
} from "./next-active-tab.js";
import {
	flushPreferencesForUpdate,
	preferenceGeneration,
} from "./preferences.js";
import { RepositoryBackends } from "./repository-backends.js";
import { RepositoryTabs, repositoryPathKey } from "./repository-tabs.svelte.js";
import { restoredTabs } from "./restored-tabs.js";
import type { Scheduler } from "./scheduler.js";
import { savedMachineGrouping } from "./shared-settings.js";
import { TabArrangement } from "./tab-arrangement.svelte.js";
import { removeTab } from "./tab-groups.js";
import { openTabSession, type TabSession } from "./tab-session.js";
import { TabStates } from "./tab-states.svelte.js";
import { groupOf, type TabStrip } from "./tab-strip.js";
import { createTabId, type TabInfo } from "./tab-types.js";
import { showToast } from "./toast.svelte.js";
import type { UpdateCapture } from "./updates-lifecycle.js";

interface WindowTabsView {
	readonly scheduler: Scheduler;
	/** Whether the window takes no input. */
	frozen(): boolean;
	/** Whether the settings a repository is drawn under are known. */
	drawable(): boolean;
	/** Whether a repository the user chose is still opening in the tab. */
	opening(tabId: string): boolean;
	/** Scrolls the strip to the selected tab. */
	revealActive(): void;
	/** Hears that the repository a tab was restored with did not open. */
	onunopened(tabId: string, path: string, error: unknown): void;
	/** Hears that a fetch of every remote of a repository finished. */
	onfetched(path: string): void;
}

/** The window's tabs and the repositories open in them, saved for the next
 *  launch as they change. Construct during component initialisation. */
export class WindowTabs {
	readonly states: TabStates;
	readonly repositories: RepositoryTabs;
	/** The group whose name and color are being edited in the strip. */
	editingGroup = $state<string | null>(null);
	readonly #arrangement = new TabArrangement();
	readonly #backends = new RepositoryBackends();
	readonly #failedTabs = new FailedGroupTabs();
	#restored = $state(false);
	#restoreError = $state<string | null>(null);
	/** The tab the window opened on, until the user selects another. */
	#openedOn: string | null = null;
	#session: TabSession | undefined;
	#blankRequested = false;
	#disposed = false;

	constructor(private readonly view: WindowTabsView) {
		this.states = new TabStates((tabId) => {
			const path = this.find(tabId)?.repoPath;
			if (path) view.onfetched(path);
		});
		const badges = new DirtyBadges({
			scheduler: view.scheduler,
			paths: () => this.paths,
			undrawn: (path) => {
				const tab = this.all.find(({ repoPath }) => repoPath === path);
				return tab && !this.isDrawn(tab) ? tab : undefined;
			},
		});
		this.repositories = new RepositoryTabs(view.scheduler, {
			open: (path) => this.#backends.open(path),
			close: (path) => this.#closeUnshown(path),
			loadUnvisitedBadge: ({ repoPath }) => badges.read(repoPath),
			failed: ({ id, repoPath }, error) => view.onunopened(id, repoPath, error),
		});

		$effect(() => this.#openSelected());
		$effect(() => {
			if (this.#arrangement.unfoldSelected()) untrack(() => this.#save());
		});
		onMount(() => void this.restore());
		onDestroy(() => {
			this.#disposed = true;
			this.repositories.dispose();
		});
	}

	get all(): readonly TabInfo[] {
		return this.#arrangement.tabs;
	}

	get strip(): TabStrip<TabInfo> {
		return this.#arrangement.strip;
	}

	/** The groups Trunk made for other machines. */
	get machines(): TabArrangement["machines"] {
		return this.#arrangement.machines;
	}

	get activeId(): string {
		return this.#arrangement.activeId;
	}

	get active(): TabInfo | undefined {
		return this.find(this.activeId);
	}

	/** Every repository a tab shows. */
	get paths(): readonly string[] {
		return this.all.flatMap(({ repoPath }) => (repoPath ? [repoPath] : []));
	}

	/** Whether the tabs of the last run are back. */
	get restored(): boolean {
		return this.#restored;
	}

	get restoreError(): string | null {
		return this.#restoreError;
	}

	find(tabId: string): TabInfo | undefined {
		return this.#arrangement.find(tabId);
	}

	/** The tab a repository is open in, which is never more than one. */
	showing(path: string): TabInfo | undefined {
		return this.#arrangement.showing(path);
	}

	/** Whether the tab's repository is ready and has been selected once, so its
	 *  view is on the page. */
	isDrawn(tab: TabInfo): boolean {
		return this.view.drawable() && this.repositories.wasVisited(tab);
	}

	/** Whether the tab has read back what the last run left unsaved in its
	 *  repository. One not shown yet has nothing to read. */
	isRecovered(tab: TabInfo): boolean {
		if (!tab.repoPath) return true;

		const { recovery } = this.states.of(tab.id);
		if (recovery) return recovery.error === null;

		return tab.id !== this.activeId && !this.isDrawn(tab);
	}

	/** Whether unsaved merge output keeps the tab's repository open, which it
	 *  tells the user. */
	isHeldByDraft(tab: TabInfo): boolean {
		if (!tab.repoPath) return false;

		const reason = mergeDraftBlocker(
			this.states.of(tab.id).mergePicks,
			tab.repoPath,
			"closing this repository",
		);
		if (reason) showToast(reason, "error");

		return reason !== null;
	}

	activate(tabId: string): void {
		if (tabId === this.activeId && !this.view.frozen())
			this.view.revealActive();
		this.#change(() => {
			this.#arrangement.activeId = tabId;
		});
	}

	/** Selects the tab at a place in the strip counted from 1, or the last one
	 *  when the strip has fewer. */
	activateAt(place: number): void {
		const tab = this.all[Math.min(place, this.all.length) - 1];
		if (tab) this.activate(tab.id);
	}

	/** Selects the tab beside the selected one, around the ends of the strip. */
	activateBeside(step: 1 | -1): void {
		const count = this.all.length;
		if (count === 0) return;

		const from = this.all.findIndex(({ id }) => id === this.activeId);
		this.activate(this.all[(from + step + count) % count].id);
	}

	/** Selects the blank tab, adding one when there is none. */
	add(): void {
		if (this.view.frozen()) return;

		if (!this.#restored) {
			this.#blankRequested = true;
			return;
		}

		const blank = this.#blank();
		if (blank) delete blank.fallback;
		this.activate(blank?.id ?? this.#addBlank({}));
	}

	close(tabId: string): void {
		this.#closeInto(tabId, removeTab(this.strip, tabId));
	}

	/** Closes a tab without waiting for what its repository still runs. */
	forceClose(tabId: string): void {
		this.#closeInto(tabId, removeTab(this.strip, tabId), ({ id, repoPath }) => {
			this.states.forget(id);
			if (repoPath) void this.#backends.close(repoPath, "force_close_repo");
		});
	}

	closeOthers(keptId: string): void {
		const others = this.all.filter(({ id }) => id !== keptId);
		this.#finishClose(closeKeepingGroups(this.strip, others), keptId);
	}

	closeAll(): void {
		this.#finishClose(closeKeepingGroups(this.strip, this.all), null);
	}

	/** Closes the tab whose repository was restored and did not open. */
	closeUnopened(tabId: string, path: string, error: unknown): void {
		const tab = this.find(tabId);
		if (tab?.repoPath !== path || this.repositories.isReady(tab)) return;

		showToast(
			`Closed the tab for ${tab.repoName} because it could not be opened: ${errorMessage(error, "unknown error")}`,
			"error",
		);
		if (this.activeId === tabId && this.#openedOn === tabId)
			this.#arrangement.activeId = firstShownBesides(this.strip, tabId) ?? "";
		const group = groupOf(this.strip.groups, tabId);
		if (!group) {
			this.close(tabId);
			return;
		}

		const failed = this.#failedTabs.add(group, tab);
		const next = closeFailed(this.strip, tabId, failed);
		if (next.closed.some(({ id }) => id === group.id))
			this.#failedTabs.forget(group.id);
		this.#closeInto(tabId, next);
	}

	/** Shows a repository that has just opened in the tab it was chosen from, or
	 *  selects the tab already showing it. */
	show(tab: TabInfo, path: string, name: string): void {
		const placement = this.#arrangement.placementOf(tab.id, path);
		if (placement.kind === "reopen") this.#reopen(placement.group);
		const existing = this.showing(path);
		if (existing) this.#showIn(existing, tab);
		else this.#replace(tab, path, name);
		this.#save();
	}

	/** Puts in place a strip the user arranged. */
	arrange(next: TabStrip<TabInfo>): void {
		this.#change(() => this.#arrangement.arrange(next));
	}

	/** Puts a tab in a group of its own and starts editing it. */
	startGroup(tabId: string): void {
		this.#change(() => {
			this.editingGroup = this.#arrangement.startGroup(tabId);
		});
	}

	/** Folds a group's tabs away or shows them again. */
	fold(groupId: string): void {
		this.#change(() => this.#arrangement.fold(groupId));
	}

	ungroup(groupId: string): void {
		this.#change(() => this.#arrangement.ungroup(groupId));
	}

	/** Closes a group's tabs and keeps the group in the strip to reopen. */
	closeGroup(groupId: string): void {
		const group = this.strip.groups.find(({ id }) => id === groupId);
		if (!group) return;

		this.#finishClose(
			closeWholeGroup(this.strip, group),
			activeAfterFold(this.strip, groupId, this.activeId),
		);
		if (!this.strip.groups.some(({ id }) => id === groupId))
			this.#failedTabs.forget(groupId);
	}

	/** Reopens a closed group and selects its first tab. */
	reopenGroup(groupId: string): void {
		const [first] = this.#reopen(groupId);
		if (!first) return;

		this.activate(first.id);
		const blank = this.all.find(
			({ fallback, repoPath }) => fallback && repoPath === null,
		);
		if (
			blank &&
			!this.view.opening(blank.id) &&
			!groupOf(this.strip.groups, blank.id)
		)
			this.close(blank.id);
	}

	forgetGroup(groupId: string): void {
		this.#failedTabs.forget(groupId);
		this.arrange(forgetGroup(this.strip, groupId));
	}

	/** Brings back the tabs of the last run, or says why it cannot. */
	async restore(): Promise<void> {
		this.#restoreError = null;
		try {
			const [session, grouping] = await Promise.all([
				openTabSession(),
				savedMachineGrouping.read(),
			]);
			if (this.#disposed) return;

			this.#session = session;
			const saved = restoredTabs(session, grouping);
			for (const { id } of saved.strip.tabs) this.states.create(id);
			this.repositories.restore(saved.strip.tabs);
			this.#arrangement.restore(saved);
			this.#openedOn = saved.activeId;
			this.#restored = true;
		} catch (error) {
			if (!this.#disposed)
				this.#restoreError = errorMessage(error, "Unknown error");
			return;
		}

		if (this.#blankRequested) this.add();
		else if (this.all.length === 0) this.#fallBack();
	}

	/** What a restart into an update has to save of the tabs. */
	captureForUpdate(): UpdateCapture {
		const snapshot = this.#arrangement.snapshot();
		const session = this.#session;

		return {
			generation: JSON.stringify([snapshot, preferenceGeneration()]),
			blocker:
				session && this.#restored
					? null
					: "Wait for your tabs to finish opening before restarting.",
			flush: async (permit) => {
				await flushPreferencesForUpdate(permit);
				await session?.saveForUpdate(snapshot, permit);
			},
		};
	}

	/** Makes a change the user asked for and saves it. */
	#change(edit: () => void): void {
		if (this.view.frozen()) return;

		edit();
		this.#save();
	}

	#openSelected(): void {
		const tabs = this.all.map(({ id, repoPath }) => ({ id, repoPath }));
		const { activeId } = this;
		if (this.#openedOn !== activeId) this.#openedOn = null;

		untrack(() => this.repositories.update(tabs, activeId));
	}

	#blank(): TabInfo | undefined {
		return this.all.find(({ repoPath }) => repoPath === null);
	}

	#addBlank(kind: Pick<TabInfo, "fallback">): string {
		const id = createTabId();
		this.states.create(id);
		this.#arrangement.append({
			id,
			repoPath: null,
			repoName: "New Tab",
			...kind,
			dirty: false,
		});

		return id;
	}

	/** Selects a blank tab because no other tab is left to select. */
	#fallBack(): void {
		this.activate(this.#blank()?.id ?? this.#addBlank({ fallback: true }));
	}

	/** Closes one tab into the strip `next` leaves, selecting the tab Chromium
	 *  would when it was the selected one. */
	#closeInto(
		tabId: string,
		next: TabStrip<TabInfo>,
		release?: (tab: TabInfo) => void,
	): void {
		if (!this.find(tabId)) return;

		const nextActive =
			this.activeId === tabId ? activeAfterClose(this.strip, tabId) : null;
		this.#finishClose(next, nextActive, release);
	}

	/** Puts in place the strip a close leaves and releases each tab it took away.
	 *  The tab `nextActive` names is selected, and when the selected tab is gone
	 *  with nothing named in its place, a new tab opens. */
	#finishClose(
		next: TabStrip<TabInfo>,
		nextActive: string | null,
		release = (tab: TabInfo) => this.#release(tab),
	): void {
		if (this.view.frozen()) return;

		const kept = new Set(next.tabs.map(({ id }) => id));
		const closing = this.all.filter(({ id }) => !kept.has(id));
		if (closing.some((tab) => this.isHeldByDraft(tab))) return;

		this.#arrangement.put(next);
		for (const tab of closing) release(tab);
		if (nextActive !== null) this.#arrangement.activeId = nextActive;
		if (this.active) this.#save();
		else this.#fallBack();
	}

	/** Drops a closed tab's state and closes its repository once no tab uses it,
	 *  after the tab has left the DOM so no effect of its view runs on it. */
	#release(tab: TabInfo): void {
		this.states.drop(tab);
		if (tab.repoPath) void this.repositories.closeUnused(tab.repoPath);
	}

	async #closeUnshown(path: string): Promise<void> {
		if (!this.#disposed && this.paths.includes(path)) return;

		await this.#backends.close(path, "close_repo");
	}

	/** Selects the tab a repository is already open in, and closes the blank tab
	 *  it was chosen from. */
	#showIn(existing: TabInfo, chosenFrom: TabInfo): void {
		if (existing.repoPath)
			this.repositories.opened({
				id: existing.id,
				repoPath: existing.repoPath,
			});
		if (this.activeId === chosenFrom.id)
			this.#arrangement.activeId = existing.id;
		if (chosenFrom.repoPath) return;

		this.#arrangement.put(removeTab(this.strip, chosenFrom.id));
		this.states.forget(chosenFrom.id);
	}

	/** Opens a repository in a tab in place of what the tab showed. */
	#replace(tab: TabInfo, path: string, name: string): void {
		const previous = tab.repoPath;
		this.states.drop(tab);
		this.states.create(tab.id, path);
		this.repositories.opened({ id: tab.id, repoPath: path });
		delete tab.fallback;
		tab.repoPath = path;
		tab.repoName = name;
		this.#arrangement.place(tab.id, path);
		if (previous) void this.repositories.closeUnused(previous);
	}

	/** Reopens a closed group's repositories under its name and color and returns
	 *  its tabs, selecting none. A repository open in another tab moves that tab
	 *  into the group, since a repository has one tab. */
	#reopen(groupId: string): TabInfo[] {
		const group = this.strip.closed.find(({ id }) => id === groupId);
		if (!group || this.view.frozen()) return [];

		const reopened = new Map<string | null, TabInfo>();
		const fresh: TabInfo[] = [];
		for (const { repoPath, repoName } of group.tabs) {
			const key = repositoryPathKey(repoPath);
			if (reopened.has(key)) continue;

			const open = repoPath ? this.showing(repoPath) : undefined;
			const tab = open ?? {
				id: createTabId(),
				repoPath,
				repoName,
				dirty: false,
			};
			reopened.set(key, tab);
			if (!open) fresh.push(tab);
		}

		for (const { id, repoPath } of fresh) this.states.create(id, repoPath);
		this.#failedTabs.forget(groupId);
		this.repositories.restore(fresh);
		const tabs = [...reopened.values()];
		this.arrange(reopenGroup(this.strip, groupId, tabs));

		return tabs;
	}

	/** Sends the tabs to be saved at once, so that a choice made just before the
	 *  app quits is already on its way. */
	#save(): void {
		const saving = this.#session?.save(this.#arrangement.snapshot());
		void saving?.catch((error) => {
			if (this.#disposed) return;

			showToast(
				`Could not save tabs: ${errorMessage(error, "unknown error")}`,
				"error",
			);
		});
	}
}
