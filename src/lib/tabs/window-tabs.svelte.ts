import { onDestroy, onMount, untrack } from "svelte";
import { reasonOf } from "../error-report.js";
import { machineConnections } from "../machines/machine-connections.svelte.js";
import { mergeDraftBlocker } from "../merge/merge-picks.js";
import { machineOf } from "../path.js";
import type { Scheduler } from "../scheduler.js";
import { showToast } from "../toast.svelte.js";
import type { UpdateCapture } from "../updates/updates-lifecycle.js";
import { closeFailed, forgetGroup, reopenGroup } from "./closed-groups.js";
import {
	closeKeepingGroups,
	closeWholeGroup,
	FailedGroupTabs,
} from "./closing-tabs.js";
import { DirtyBadges } from "./dirty-badges.svelte.js";
import {
	activeAfterClose,
	activeAfterFold,
	firstShownBesides,
} from "./next-active-tab.js";
import { reopenedTabs } from "./reopened-tabs.js";
import { RepositoryBackends } from "./repository-backends.js";
import {
	type OpenRepositoryTab,
	RepositoryTabs,
} from "./repository-tabs.svelte.js";
import type { RestoredTabs } from "./restored-tabs.js";
import { SavedTabs } from "./saved-tabs.svelte.js";
import { TabArrangement } from "./tab-arrangement.svelte.js";
import { removeTab } from "./tab-groups.js";
import type { TabInfo } from "./tab-info.js";
import { TabStates } from "./tab-states.svelte.js";
import { groupOf, type TabStrip } from "./tab-strip.js";

interface WindowTabsView {
	readonly scheduler: Scheduler;
	readonly newId: () => string;
	groupsMachines(): boolean;
	frozen(): boolean;
	drawable(): boolean;
	opening(tabId: string): boolean;
	revealActive(): void;
	onunopened(tab: OpenRepositoryTab, error: unknown): void;
	onfetched(path: string): void;
	onunrecovered(error: string): void;
}

interface ShownRepository {
	readonly path: string;
	readonly name: string;
}

export type ShownTabs = Pick<
	WindowTabs,
	| "strip"
	| "machines"
	| "activeId"
	| "editingGroup"
	| "isDirty"
	| "activate"
	| "add"
	| "close"
	| "forceClose"
	| "arrange"
	| "fold"
	| "ungroup"
	| "closeGroup"
	| "reopenGroup"
>;

export class WindowTabs {
	readonly states: TabStates;
	readonly repositories: RepositoryTabs;
	editingGroup = $state<string | null>(null);
	readonly #arrangement: TabArrangement;
	readonly #backends = new RepositoryBackends();
	readonly #failedTabs = new FailedGroupTabs();
	readonly #connections = machineConnections();
	readonly #saved: SavedTabs;
	#openedOn: string | null = null;
	#blankRequested = false;
	#disposed = false;

	constructor(private readonly view: WindowTabsView) {
		this.#arrangement = new TabArrangement(view);
		this.#saved = new SavedTabs(() => this.#arrangement.snapshot(), view.newId);
		this.states = new TabStates({
			onfetched: (tabId) => {
				const path = this.find(tabId)?.repoPath;
				if (path) view.onfetched(path);
			},
			onunrecovered: (error) => view.onunrecovered(error),
		});
		const badges = new DirtyBadges({
			scheduler: view.scheduler,
			paths: () => this.paths,
			undrawn: (path) => {
				const tab = this.all.find(({ repoPath }) => repoPath === path);
				return tab && !this.isDrawn(tab) ? this.states.of(tab.id) : undefined;
			},
		});
		this.repositories = new RepositoryTabs(view.scheduler, {
			open: (path) => this.#backends.open(path),
			close: (path) => this.#closeUnshown(path),
			loadUnvisitedBadge: ({ repoPath }) => badges.read(repoPath),
			unreached: (path) => {
				const machine = machineOf(path);
				if (machine !== null) this.#connections?.refused(machine);
			},
			failed: (tab, error) => view.onunopened(tab, error),
		});

		$effect(() => this.#openSelected());
		$effect(() => {
			if (this.#arrangement.unfoldSelected()) untrack(() => this.#saved.save());
		});
		onMount(() => void this.restore());
		onDestroy(() => {
			this.#disposed = true;
			this.#saved.dispose();
			this.repositories.dispose();
		});
	}

	get all(): readonly TabInfo[] {
		return this.#arrangement.tabs;
	}

	get strip(): TabStrip<TabInfo> {
		return this.#arrangement.strip;
	}

	get machines(): TabArrangement["machines"] {
		return this.#arrangement.machines;
	}

	get activeId(): string {
		return this.#arrangement.activeId;
	}

	get active(): TabInfo | undefined {
		return this.find(this.activeId);
	}

	get paths(): readonly string[] {
		return this.all.flatMap(({ repoPath }) => (repoPath ? [repoPath] : []));
	}

	get restored(): boolean {
		return this.#saved.restored;
	}

	get restoreError(): string | null {
		return this.#saved.restoreError;
	}

	find(tabId: string): TabInfo | undefined {
		return this.#arrangement.find(tabId);
	}

	showing(path: string): TabInfo | undefined {
		return this.#arrangement.showing(path);
	}

	isDrawn(tab: TabInfo): boolean {
		return this.view.drawable() && this.repositories.wasVisited(tab);
	}

	isDirty(tabId: string): boolean {
		return this.states.of(tabId).dirty;
	}

	isRecovered(tab: TabInfo): boolean {
		if (!tab.repoPath || this.repositories.waitsForItsMachine(tab)) return true;

		const recovery = this.states.of(tab.id).recovery;
		if (recovery) return recovery.error === null;

		return tab.id !== this.activeId && !this.isDrawn(tab);
	}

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
		if (tabId === this.activeId && !this.view.frozen()) {
			this.view.revealActive();
		}
		this.#change(() => {
			this.#arrangement.activeId = tabId;
		});
	}

	activateAt(place: number): void {
		const tab = this.all[Math.min(place, this.all.length) - 1];
		if (tab) this.activate(tab.id);
	}

	activateBeside(step: 1 | -1): void {
		const count = this.all.length;
		const from = this.all.findIndex(({ id }) => id === this.activeId);
		const beside = this.all[(from + step + count) % count];
		if (beside) this.activate(beside.id);
	}

	add(): void {
		if (this.view.frozen()) return;

		if (!this.restored) {
			this.#blankRequested = true;
			return;
		}

		const blank = this.#blank();
		if (blank?.fallback) {
			const { id, repoPath, repoName } = blank;
			this.#arrangement.replace({ id, repoPath, repoName });
		}
		this.activate(blank?.id ?? this.#addBlank({}));
	}

	close(tabId: string): void {
		this.#closeInto(tabId, removeTab(this.strip, tabId));
	}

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

	closeUnopened(unopened: OpenRepositoryTab, error: unknown): void {
		const tabId = unopened.id;
		const tab = this.find(tabId);
		if (tab?.repoPath !== unopened.repoPath || this.repositories.isReady(tab)) {
			return;
		}

		showToast(
			`Closed the tab for ${tab.repoName} because it could not be opened: ${reasonOf(error)}`,
			"error",
		);
		if (this.activeId === tabId && this.#openedOn === tabId) {
			this.#arrangement.activeId = firstShownBesides(this.strip, tabId) ?? "";
		}
		const group = groupOf(this.strip.groups, tabId);
		if (!group) {
			this.close(tabId);
			return;
		}

		const failed = this.#failedTabs.add(group, tab);
		const next = closeFailed(this.strip, tabId, failed);
		if (next.closed.some(({ id }) => id === group.id)) {
			this.#failedTabs.forget(group.id);
		}
		this.#closeInto(tabId, next);
	}

	show(tabId: string, { path, name }: ShownRepository): void {
		const tab = this.find(tabId);
		if (!tab) return;

		const placement = this.#arrangement.placementOf({
			id: tabId,
			repoPath: path,
		});
		if (placement.kind === "reopen") this.#reopen(placement.group);
		const existing = this.showing(path);
		if (existing) this.#showIn(existing, { chosenFrom: tab });
		else this.#replace(tab, { path, name });
		this.#saved.save();
	}

	arrange(next: TabStrip<TabInfo>): void {
		this.#change(() => this.#arrangement.arrange(next));
	}

	startGroup(tabId: string): void {
		this.#change(() => {
			this.editingGroup = this.#arrangement.startGroup(tabId);
		});
	}

	fold(groupId: string): void {
		this.#change(() => this.#arrangement.fold(groupId));
	}

	ungroup(groupId: string): void {
		this.#change(() => this.#arrangement.ungroup(groupId));
	}

	closeGroup(groupId: string): void {
		const group = this.strip.groups.find(({ id }) => id === groupId);
		if (!group) return;

		this.#finishClose(
			closeWholeGroup(this.strip, group),
			activeAfterFold(this.strip, { groupId, activeId: this.activeId }),
		);
		if (!this.strip.groups.some(({ id }) => id === groupId)) {
			this.#failedTabs.forget(groupId);
		}
	}

	reopenGroup(groupId: string): void {
		const first = this.#reopen(groupId).at(0);
		if (!first) return;

		this.activate(first.id);
		const blank = this.all.find(
			({ fallback, repoPath }) => fallback && repoPath === null,
		);
		if (
			blank &&
			!this.view.opening(blank.id) &&
			!groupOf(this.strip.groups, blank.id)
		) {
			this.close(blank.id);
		}
	}

	forgetGroup(groupId: string): void {
		this.#failedTabs.forget(groupId);
		this.arrange(forgetGroup(this.strip, groupId));
	}

	async restore(): Promise<void> {
		const back = await this.#saved.restore((saved) => this.#putBack(saved));
		if (!back) return;

		if (this.#blankRequested) this.add();
		else if (this.all.length === 0) this.#fallBack();
	}

	captureForUpdate(): UpdateCapture {
		return this.#saved.captureForUpdate();
	}

	#change(edit: () => void): void {
		if (this.view.frozen()) return;

		edit();
		this.#saved.save();
	}

	#putBack({ strip, machines, activeId }: RestoredTabs): void {
		for (const tab of strip.tabs) this.states.create(tab);
		this.repositories.restore(strip.tabs);
		this.#arrangement.restore({ strip, machines, activeId });
		this.#openedOn = activeId;
	}

	#openSelected(): void {
		const tabs = this.all.map(({ id, repoPath }) => ({
			id,
			repoPath,
			machineConnected: this.#isReachable(repoPath),
		}));
		const activeId = this.activeId;
		if (this.#openedOn !== activeId) this.#openedOn = null;

		untrack(() => this.repositories.update(tabs, activeId));
	}

	#isReachable(repoPath: string | null): boolean {
		const machine = repoPath === null ? null : machineOf(repoPath);

		return machine === null || !this.#connections?.notConnected(machine);
	}

	#blank(): TabInfo | undefined {
		return this.all.find(({ repoPath }) => repoPath === null);
	}

	#addBlank(kind: Pick<TabInfo, "fallback">): string {
		const id = this.view.newId();
		const blank = { id, repoPath: null };
		this.states.create(blank);
		this.#arrangement.append({ ...blank, repoName: "New Tab", ...kind });

		return id;
	}

	#fallBack(): void {
		this.activate(this.#blank()?.id ?? this.#addBlank({ fallback: true }));
	}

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
		if (this.active) this.#saved.save();
		else this.#fallBack();
	}

	/** The repository closes after the tab has left the DOM, so no effect of
	 *  its view runs on it. */
	#release(tab: TabInfo): void {
		this.states.drop(tab);
		if (tab.repoPath) void this.repositories.closeUnused(tab.repoPath);
	}

	async #closeUnshown(path: string): Promise<void> {
		if (!this.#disposed && this.paths.includes(path)) return;

		await this.#backends.close(path, "close_repo");
	}

	#showIn(
		existing: TabInfo,
		{ chosenFrom }: { readonly chosenFrom: TabInfo },
	): void {
		if (existing.repoPath) {
			this.repositories.opened({
				id: existing.id,
				repoPath: existing.repoPath,
			});
		}
		if (this.activeId === chosenFrom.id) {
			this.#arrangement.activeId = existing.id;
		}
		if (chosenFrom.repoPath) return;

		this.#arrangement.put(removeTab(this.strip, chosenFrom.id));
		this.states.forget(chosenFrom.id);
	}

	#replace(tab: TabInfo, { path, name }: ShownRepository): void {
		const opened = { id: tab.id, repoPath: path };

		this.states.drop(tab);
		this.states.create(opened);
		this.repositories.opened(opened);
		this.#arrangement.replace({ ...opened, repoName: name });
		this.#arrangement.place(opened);

		if (tab.repoPath) void this.repositories.closeUnused(tab.repoPath);
	}

	#reopen(groupId: string): readonly TabInfo[] {
		const group = this.strip.closed.find(({ id }) => id === groupId);
		if (!group || this.view.frozen()) return [];

		const { tabs, fresh } = reopenedTabs(
			group,
			(path) => this.showing(path),
			this.view.newId,
		);
		for (const tab of fresh) this.states.create(tab);
		this.#failedTabs.forget(groupId);
		this.repositories.restore(fresh);
		this.arrange(reopenGroup(this.strip, groupId, tabs));

		return tabs;
	}
}
