import { setImmediate } from "node:timers";
import { render } from "@testing-library/svelte";
import { tick } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { TabGroup } from "../../lib/tabs/tab-strip.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import { WindowTabs } from "../../lib/tabs/window-tabs.svelte.js";
import ComponentScope from "./component-scope.svelte";
import { RepositoryReadHost } from "./repository-read-host.js";

interface SavedTabs {
	readonly repositories: readonly string[];
	readonly selected: string;
	readonly groups?: readonly TabGroup[];
}

/** The window's tabs over the Tauri transport, without the window. A tab's id
 *  and name are its repository's. */
export class WindowTabsHarness {
	readonly host = new RepositoryReadHost();
	/** Whether the window takes no input. */
	frozen = false;
	readonly #clock = new FakeScheduler();
	#idsMade = 0;
	#tabs: WindowTabs | undefined;
	#view: ReturnType<typeof render> | undefined;

	constructor() {
		this.host.install();
	}

	get tabs(): WindowTabs {
		if (!this.#tabs) throw new Error("the tabs have not been opened");

		return this.#tabs;
	}

	/** The repositories in the order the strip shows them, a blank tab as null. */
	get strip(): readonly (string | null)[] {
		return this.tabs.strip.tabs.map(({ repoPath }) => repoPath);
	}

	get selected(): string | null | undefined {
		return this.tabs.active?.repoPath;
	}

	/** Opens the window on saved tabs. Every repository opens but the `missing`. */
	async open(
		{ repositories, selected, groups = [] }: SavedTabs,
		missing: readonly string[] = [],
	): Promise<void> {
		this.host.preferences.set("open_tabs", repositories.map(savedTab));
		this.host.preferences.set("active_tab_id", selected);
		this.host.preferences.set("tab_groups", { groups });
		for (const path of missing) this.#failToOpen(path);

		this.#view = render(ComponentScope, {
			init: () => {
				this.#tabs = new WindowTabs({
					scheduler: this.#clock,
					newId: () => `new-${++this.#idsMade}`,
					frozen: () => this.frozen,
					drawable: () => true,
					opening: () => false,
					revealActive: () => {},
					onunopened: (tab, error) => this.tabs.closeUnopened(tab, error),
					onfetched: () => {},
					onunrecovered: () => {},
				});
			},
		});
		await this.settle();
	}

	/** Draws the selected repository, which lets the ones behind it open. */
	async drawSelected(): Promise<void> {
		if (this.tabs.active) this.tabs.repositories.viewReady(this.tabs.active);

		while (this.#clock.pendingForeground > 0) {
			this.#clock.flushForeground();
			await this.settle();
		}
	}

	async settle(): Promise<void> {
		await new Promise<void>((resolve) => setImmediate(resolve));
		await tick();
	}

	/** The repositories the next launch would open. */
	get saved(): readonly (string | null)[] {
		const tabs = this.host.preferences.get("open_tabs") as TabInfo[];
		return tabs.map(({ repoPath }) => repoPath);
	}

	#failToOpen(path: string): void {
		const opening = this.host.holdNextReply(
			"open_repo",
			(args) => args.path === path,
		);
		void opening.entered.then(() =>
			opening.reject({ code: "not_found", message: "No such folder" }),
		);
	}

	dispose(): void {
		this.#view?.unmount();
		this.host.dispose();
	}
}

function savedTab(repository: string): TabInfo {
	return { id: repository, repoPath: repository, repoName: repository };
}
