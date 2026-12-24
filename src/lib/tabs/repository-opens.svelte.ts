import { onDestroy, untrack } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { open as chooseFolder } from "../dialog.js";
import { errorMessage } from "../error-report.js";
import { trackPending } from "../invoke.js";
import { machineOf, repositoryName } from "../path.js";
import { addRecentRepo, type RecentRepo } from "../picker/recent-repos.js";
import { showToast } from "../toast.svelte.js";
import type { OpenRepositoryTab } from "./repository-tabs.svelte.js";
import { repositoryToOpen } from "./repository-to-open.js";
import type { WindowTabs } from "./window-tabs.svelte.js";

interface RepositoryOpensView {
	readonly tabs: WindowTabs;
	/** Whether the window takes no input. */
	frozen(): boolean;
	/** Scrolls the strip to the selected tab. */
	revealActive(): void;
}

/** The list of recent repositories, open over the tab it opens one in. */
interface RepositoryPicker {
	readonly tabId: string;
}

/** A repository opening in a tab, as its welcome screen shows it. */
export interface Opening {
	/** The machine it connects to, for a repository on another one. */
	readonly machine: string | null;
	cancel(): void;
}

interface RestoreFailure {
	readonly tab: OpenRepositoryTab;
	readonly error: unknown;
}

/** One choice of a repository, from when the user makes it until it opens,
 *  fails, or another replaces it. */
class PendingOpen {
	name = $state("repository");
	/** The machine the open connects to, once the repository chosen is on
	 *  another one. */
	machine = $state<string | null>(null);
	/** Whether the choice is made, so the picker can close. */
	chosen: boolean;
	/** Why the repository the tab was restored with did not open. The tab still
	 *  recovers when this choice replaces it. */
	restoreFailure: RestoreFailure | undefined;
	/** The repository once it opens, or null when it does not. */
	readonly opened: Promise<RecentRepo | null>;
	#settle: (repo: RecentRepo | null) => void = () => {};

	constructor(
		choice: RecentRepo | undefined,
		readonly picker: RepositoryPicker | null,
		restoreFailure: RestoreFailure | undefined,
	) {
		if (choice) this.name = choice.name;
		this.chosen = choice !== undefined;
		this.restoreFailure = restoreFailure;
		this.opened = new Promise((resolve) => {
			this.#settle = resolve;
		});
	}

	succeed(path: string): void {
		this.#settle({ name: this.name, path });
	}

	cancel(): void {
		this.#settle(null);
	}
}

/** Opens the repositories the user chooses, one at a time in each tab, where
 *  the latest choice is the only one that shows a repository or an error.
 *  Construct during component initialisation. */
export class RepositoryOpens {
	readonly #pending = new SvelteMap<string, PendingOpen>();
	#picker = $state.raw<RepositoryPicker | null>(null);
	/** The repositories opened so far, written to Recent in the order chosen. */
	#remembered: Promise<void> = Promise.resolve();
	#disposed = false;

	constructor(private readonly view: RepositoryOpensView) {
		$effect(() => {
			const live = new Set(view.tabs.all.map(({ id }) => id));
			untrack(() => this.#dropClosed(live));
		});
		onDestroy(() => {
			this.#disposed = true;
			for (const request of this.#pending.values()) request.cancel();
		});
	}

	get picker(): RepositoryPicker | null {
		return this.#picker;
	}

	/** Opens the picker over a tab, unless it is open already. */
	showPicker(tabId: string): void {
		this.#picker ??= { tabId };
	}

	closePicker(picker: RepositoryPicker): void {
		if (this.#picker !== picker) return;

		this.#picker = null;
		const request = this.#pending.get(picker.tabId);
		if (request?.picker === picker) this.#end(picker.tabId, request);
	}

	isOpening(tabId: string): boolean {
		return this.#pending.has(tabId);
	}

	/** The name of the repository opening in a tab. */
	nameOpening(tabId: string): string | undefined {
		return this.#pending.get(tabId)?.name;
	}

	/** What a tab's welcome screen shows of its open under way, with the step
	 *  that stops it the way closing the picker does. */
	openingIn(tabId: string): Opening | null {
		const request = this.#pending.get(tabId);
		if (!request) return null;

		return {
			machine: request.machine,
			cancel: () => this.#end(tabId, request),
		};
	}

	/** Closes the tab whose restored repository did not open, once a choice the
	 *  user is making in it cannot save it. */
	restoreFailed(tab: OpenRepositoryTab, error: unknown): void {
		const request = this.#pending.get(tab.id);
		if (request) request.restoreFailure = { tab, error };
		else this.view.tabs.closeUnopened(tab, error);
	}

	/** Opens a repository in a tab: the one chosen from a list of recent ones,
	 *  or one the user picks a folder for. */
	async open(
		tabId: string,
		choice?: RecentRepo,
		picker: RepositoryPicker | null = null,
	): Promise<void> {
		if (
			!this.view.tabs.find(tabId) ||
			this.view.frozen() ||
			(picker && this.#picker !== picker)
		) {
			return;
		}

		const previous = this.#pending.get(tabId);
		previous?.cancel();
		if (!picker) this.view.tabs.states.of(tabId).openError = null;
		const request = new PendingOpen(choice, picker, previous?.restoreFailure);
		this.#pending.set(tabId, request);
		this.#remember(request.opened);

		try {
			const path = choice
				? choice.path
				: await this.#chooseRepository(tabId, request);
			if (path !== null) await this.#openPath(tabId, request, path);
		} catch (error) {
			if (this.#isCurrent(tabId, request)) this.#report(tabId, request, error);
		} finally {
			if (this.#pending.get(tabId) === request) this.#closePickerOf(request);
			this.#end(tabId, request);
		}
	}

	/** The repository of the folder the user picks, or null when they pick none
	 *  or change their mind. */
	async #chooseRepository(
		tabId: string,
		request: PendingOpen,
	): Promise<string | null> {
		const isCurrent = () => this.#isCurrent(tabId, request);
		const folder = await chooseFolder({ directory: true, multiple: false });
		if (typeof folder !== "string" || !isCurrent()) return null;

		// Finding the repository the folder lies in already asks its machine.
		request.machine = machineOf(folder);
		request.name = repositoryName(folder);
		const path = await repositoryToOpen(folder, isCurrent);
		if (path === null || !isCurrent()) return null;

		request.name = repositoryName(path);
		request.chosen = true;

		return path;
	}

	async #openPath(
		tabId: string,
		request: PendingOpen,
		path: string,
	): Promise<void> {
		request.machine = machineOf(path);
		const { tabs } = this.view;
		const target = tabs.showing(path);
		if (!target && this.#isHeldByDraft(tabId)) return;

		if (!target || !tabs.repositories.isReady(target)) {
			await tabs.repositories.openForTab(target?.repoPath ?? path, (opened) =>
				this.#show(tabId, request, opened),
			);
		} else if (target.id !== tabId) {
			this.#show(tabId, request, target.repoPath ?? path);
		} else if (tabs.activeId === tabId) {
			this.view.revealActive();
		}
	}

	#show(tabId: string, request: PendingOpen, path: string): void {
		if (!this.#isCurrent(tabId, request)) return;

		const { tabs } = this.view;
		// The user can edit Output or close the destination tab during the open.
		if (!tabs.showing(path) && this.#isHeldByDraft(tabId)) return;

		tabs.show(tabId, { path, name: request.name });
		request.succeed(path);
	}

	#report(tabId: string, request: PendingOpen, error: unknown): void {
		if (request.picker) {
			showToast(
				`Could not open ${request.name}: ${errorMessage(error, "unknown error")}`,
				"error",
			);
		} else {
			this.view.tabs.states.of(tabId).openError = errorMessage(
				error,
				"Failed to open repository",
			);
		}
	}

	#isCurrent(tabId: string, request: PendingOpen): boolean {
		return (
			!this.#disposed &&
			this.#pending.get(tabId) === request &&
			this.view.tabs.find(tabId) !== undefined
		);
	}

	#isHeldByDraft(tabId: string): boolean {
		const tab = this.view.tabs.find(tabId);

		return tab !== undefined && this.view.tabs.isHeldByDraft(tab);
	}

	#closePickerOf(request: PendingOpen): void {
		if (request.chosen && this.#picker === request.picker) this.#picker = null;
	}

	/** Ends a choice, leaving a newer one in its tab alone. */
	#end(tabId: string, request: PendingOpen): void {
		request.cancel();
		if (this.#pending.get(tabId) !== request) return;

		this.#pending.delete(tabId);
		const failure = request.restoreFailure;
		if (failure) this.view.tabs.closeUnopened(failure.tab, failure.error);
	}

	/** Ends what is opening in tabs that have closed. */
	#dropClosed(live: ReadonlySet<string>): void {
		for (const [tabId, request] of this.#pending) {
			if (live.has(tabId)) continue;

			request.cancel();
			this.#pending.delete(tabId);
		}
		if (this.#picker && !live.has(this.#picker.tabId)) {
			this.closePicker(this.#picker);
		}
	}

	#remember(opened: Promise<RecentRepo | null>): void {
		this.#remembered = trackPending(
			this.#remembered.then(async () => {
				const repo = await opened;
				if (repo && !this.#disposed) await this.#addToRecent(repo);
			}),
		);
	}

	async #addToRecent(repo: RecentRepo): Promise<void> {
		try {
			await addRecentRepo(repo);
		} catch (error) {
			if (this.#disposed) return;

			showToast(
				`Opened ${repo.name}, but could not save it in Recent: ${errorMessage(error, "unknown error")}`,
				"error",
			);
		}
	}
}
