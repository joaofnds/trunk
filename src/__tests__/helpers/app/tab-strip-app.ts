import { fireEvent, screen } from "@testing-library/svelte";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import type { ClosedGroup, TabGroup } from "../../../lib/tabs/tab-strip.js";
import { repliesShown } from "../replies-shown.js";
import { chipOf, tabNamed } from "../tab-strip-parts.js";
import { StartupHarness } from "./startup-harness.js";

interface SavedStrip {
	readonly open: readonly string[];
	readonly groups?: readonly TabGroup[];
	readonly closed?: readonly ClosedGroup<TabInfo>[];
	readonly active?: string;
	/** Repositories that no longer open. */
	readonly gone?: readonly string[];
}

/** The window over the tabs a session before it saved, driven from its tab
 *  strip. */
export class TabStripApp extends StartupHarness {
	static async of({
		open,
		groups = [],
		closed = [],
		active = open[0],
		gone = [],
	}: SavedStrip): Promise<TabStripApp> {
		const app = new TabStripApp(open.map(savedTab), savedTab(active).id);
		app.host.preferences.set("tab_groups", { groups, closed });
		for (const name of gone) app.#failsToOpen(name);
		app.start();
		await repliesShown();

		return app;
	}

	async click(element: HTMLElement): Promise<void> {
		await fireEvent.click(element);
		await repliesShown();
	}

	async press(keys: KeyboardEventInit): Promise<void> {
		await fireEvent.keyDown(window, keys);
		await repliesShown();
	}

	async chooseOnTab(name: string, item: string): Promise<void> {
		await this.host.chooseOn(tabNamed(name), item);
	}

	async groupsOffered(tab: string): Promise<string[]> {
		await this.host.openMenuOn(tabNamed(tab));

		return this.host.contextMenu
			.items()
			.map(({ label }) => label)
			.filter((label) => label.startsWith("Add to"));
	}

	async editGroup(name: string): Promise<void> {
		await fireEvent.contextMenu(chipOf(name));
		await repliesShown();
	}

	async closeGroup(name: string): Promise<void> {
		await this.editGroup(name);
		await this.click(screen.getByRole("button", { name: "Close Group" }));
	}

	#failsToOpen(name: string): void {
		this.host.refusesNext(
			"open_repo",
			{ code: "not_found", message: `${name} is gone` },
			({ path }) => path === savedTab(name).repoPath,
		);
	}
}

export function savedTab(repoName: string): TabInfo {
	const id = repoName.toLowerCase();

	return { id, repoPath: `/${id}`, repoName };
}
