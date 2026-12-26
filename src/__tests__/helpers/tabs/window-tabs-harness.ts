import { render } from "@testing-library/svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import type { TabGroup } from "../../../lib/tabs/tab-strip.js";
import { WindowTabs } from "../../../lib/tabs/window-tabs.svelte.js";
import ComponentScope from "../component-scope.svelte";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";

interface SavedTabs {
	readonly repositories: readonly string[];
	readonly selected: string;
	readonly groups?: readonly TabGroup[];
}

export class WindowTabsHarness {
	readonly host = RepositoryReadHost.untilTestEnds();
	frozen = false;
	readonly #clock = new FakeScheduler();
	#idsMade = 0;
	#tabs: WindowTabs | undefined;

	get tabs(): WindowTabs {
		if (!this.#tabs) throw new Error("the tabs have not been opened");

		return this.#tabs;
	}

	get strip(): readonly (string | null)[] {
		return this.tabs.strip.tabs.map(({ repoPath }) => repoPath);
	}

	get selected(): string | null | undefined {
		return this.tabs.active?.repoPath;
	}

	async open(
		{ repositories, selected, groups = [] }: SavedTabs,
		missing: readonly string[] = [],
	): Promise<void> {
		this.host.preferences.set("open_tabs", repositories.map(savedTab));
		this.host.preferences.set("active_tab_id", selected);
		this.host.preferences.set("tab_groups", { groups });
		for (const path of missing) this.#failToOpen(path);

		render(ComponentScope, {
			init: () => {
				this.#tabs = new WindowTabs({
					scheduler: this.#clock,
					newId: () => `new-${++this.#idsMade}`,
					groupsMachines: () => true,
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
		await repliesShown();
	}

	async drawSelected(): Promise<void> {
		if (this.tabs.active) this.tabs.repositories.viewReady(this.tabs.active);

		while (this.#clock.pendingForeground > 0) {
			this.#clock.flushForeground();
			await repliesShown();
		}
	}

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
}

function savedTab(repository: string): TabInfo {
	return { id: repository, repoPath: repository, repoName: repository };
}
