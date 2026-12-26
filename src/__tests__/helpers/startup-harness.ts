import {
	cleanup,
	fireEvent,
	render,
	screen,
	within,
} from "@testing-library/svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import App from "../../App.svelte";
import type { CommandName } from "../../lib/invoke.js";
import type { TabInfo } from "../../lib/tabs/tab-info.js";
import { clockContext } from "./clock-context.js";
import { makeCommit } from "./factories.js";
import { graphOf } from "./graph-commits.js";
import { insideInert } from "./inert.js";
import { repliesShown } from "./replies-shown.js";
import { detailFor } from "./repo-view-host.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { stubVirtualListLayout } from "./virtual-list-layout.js";

export class StartupHarness {
	readonly host = RepositoryReadHost.untilTestEnds();
	readonly clock = new FakeScheduler();

	static withThreeTabs(): StartupHarness {
		return new StartupHarness(
			[
				{ id: "first", repoPath: "/first", repoName: "first" },
				{ id: "active", repoPath: "/active", repoName: "active" },
				{ id: "last", repoPath: "/last", repoName: "last" },
			],
			"active",
		);
	}

	constructor(tabs: readonly TabInfo[], activeId: string) {
		stubVirtualListLayout();
		this.host.preferences.set("open_tabs", tabs);
		this.host.preferences.set("active_tab_id", activeId);
		this.host.preferences.set("fetch_interval_ms", 0);
		this.host.preferences.set("column_visibility", { diff: false });
		this.host.seedGraph(
			graphOf([makeCommit({ oid: "history", summary: "restored history" })]),
		);
	}

	start(): void {
		render(App, { context: clockContext(this.clock) });
	}

	quit(): void {
		cleanup();
	}

	async launch(): Promise<void> {
		this.start();
		await this.historyShown();
	}

	async historyShown(): Promise<void> {
		await screen.findByText("restored history");
		await repliesShown();
	}

	/** The commit list of the tab the window shows. The other tabs keep theirs
	 *  mounted and out of reach. */
	commitList(): HTMLElement {
		const shown = screen
			.getAllByRole("listbox", { name: "Commits" })
			.find((list) => !insideInert(list));
		if (!shown) throw new Error("no tab shows a commit list");

		return shown;
	}

	async activate(name: string): Promise<void> {
		await fireEvent.mouseDown(screen.getByRole("tab", { name }), { button: 0 });
	}

	tabNames(): string[] {
		return this.tabs().map(nameOf);
	}

	activeTab(): string | undefined {
		return this.tabs()
			.filter((tab) => tab.getAttribute("aria-selected") === "true")
			.map(nameOf)
			.at(0);
	}

	async pickRecent(name: string): Promise<void> {
		await fireEvent.keyDown(window, { key: "r", ctrlKey: true });
		const picker = await screen.findByRole("dialog", {
			name: "Open a recent repository",
		});
		await fireEvent.click(await within(picker).findByText(name));
	}

	async prepareNextRepository(): Promise<void> {
		this.clock.advanceBy(0);
		await repliesShown();
	}

	async enterReview(): Promise<void> {
		await this.host.emit("review-toggle", null);
		await screen.findByText("No reviews in this repository");
	}

	async close(name: string): Promise<void> {
		const item = screen.getByRole("tab", { name }).parentElement;
		if (!item) throw new Error("tab has no container");

		await fireEvent.click(
			within(item).getByRole("button", { name: "Close tab" }),
		);
	}

	savedPreference(key: string): unknown {
		return this.host.preferences.get(key);
	}

	paths(command: CommandName): string[] {
		return this.host.requests
			.filter(({ cmd }) => cmd === command)
			.map(({ args }) => String(args.path));
	}

	dirty(name: string): boolean {
		const item = screen.getByRole("tab", { name }).parentElement;
		if (!item) throw new Error("tab has no container");

		return item.querySelector(".dirty-dot") !== null;
	}

	async selectedHistoryRow(): Promise<HTMLElement> {
		const summary = await screen.findByText("restored history");
		const row = summary.closest<HTMLElement>('[data-testid="commit-row"]');
		if (!row) throw new Error("history has no row");

		this.host.seedResponse("get_commit_detail", detailFor("history"));
		this.host.seedResponse("list_commit_files", []);
		this.host.seedResponse("commit_stat", {
			files_changed: 0,
			insertions: 0,
			deletions: 0,
		});
		await fireEvent.click(row);
		return row;
	}

	async clearDraft(subject: string, body: string): Promise<void> {
		await fireEvent.input(screen.getByDisplayValue(subject), {
			target: { value: "" },
		});
		await fireEvent.input(screen.getByDisplayValue(body), {
			target: { value: "" },
		});
		await repliesShown();
	}

	/** Whether the restart froze input in the tab strip and the view under it. */
	frozen(): boolean {
		const strip = insideInert(
			screen.getByRole("tablist", { name: "Repository tabs" }),
		);
		const view = insideInert(screen.getByRole("main"));
		if (strip !== view) {
			throw new Error("the restart froze only a part of the window");
		}

		return strip;
	}

	/** A restart looks for pending work again on each zero-delay tick, so tick
	 *  the clock until it asks the backend to prepare. */
	async untilRestartBegins(): Promise<void> {
		const before = this.host.count("updates_prepare");
		for (let look = 0; look < 10; look += 1) {
			this.clock.advanceBy(0);
			await repliesShown();
			if (this.host.count("updates_prepare") > before) return;
		}
		throw new Error("The restart never asked the backend to prepare.");
	}

	async advanceFetches(count: number): Promise<void> {
		for (let i = 0; i < count; i += 1) {
			this.clock.advanceBy(60_000);
			await repliesShown();
		}
	}

	private tabs(): HTMLElement[] {
		const strip = screen.getByRole("tablist", { name: "Repository tabs" });

		return within(strip).getAllByRole("tab");
	}
}

function nameOf(tab: HTMLElement): string {
	return tab.textContent?.trim() ?? "";
}
