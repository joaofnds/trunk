import { setImmediate } from "node:timers";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import App from "../../App.svelte";
import type { CommandName } from "../../lib/invoke.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import type { PersistedTab } from "../../lib/tabs/tab-types.js";
import { makeCommit } from "./factories.js";
import { detailFor } from "./repo-view-host.js";
import { RepositoryReadHost } from "./repository-read-host.js";

/** Real root component and Tauri transport, with controllable repository replies. */
export class StartupHarness {
	readonly host = new RepositoryReadHost();
	readonly clock = new FakeScheduler();
	private view?: ReturnType<typeof render>;

	/** Tabs first, active and last, with active on screen. */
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

	constructor(tabs: PersistedTab[], activeId: string) {
		this.host.install();
		installDomPolyfills();
		this.host.preferences.set("open_tabs", tabs);
		this.host.preferences.set("active_tab_id", activeId);
		this.host.preferences.set("fetch_interval_ms", 0);
		this.host.preferences.set("column_user_widths_copied", true);
		this.host.preferences.set("column_visibility", { diff: false });
		this.host.seedGraph({
			commits: [makeCommit({ oid: "history", summary: "restored history" })],
			max_columns: 1,
			has_more: false,
			checked: true,
			revision: 1,
		});
	}

	start(): void {
		this.view = render(App, { context: new Map([[SCHEDULER, this.clock]]) });
	}

	/** Starts the app and waits for the history of the repository on screen. */
	async launch(): Promise<void> {
		this.start();
		await this.historyShown();
	}

	async historyShown(): Promise<void> {
		await screen.findByText("restored history");
		await this.settle();
	}

	async settle(): Promise<void> {
		await new Promise<void>((resolve) => setImmediate(resolve));
		await tick();
	}

	async activate(name: string): Promise<void> {
		await fireEvent.mouseDown(screen.getByRole("tab", { name }), { button: 0 });
	}

	tabNames(): string[] {
		return this.tabs().map(nameOf);
	}

	/** The name of the tab on screen. */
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
		await this.settle();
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
		await this.settle();
	}

	/** Whether the restart froze input. jsdom keeps `inert` as a property with
	 *  no attribute, so no selector can see it. */
	frozen(): boolean {
		const root = this.view?.container.firstElementChild;
		if (!(root instanceof HTMLElement))
			throw new Error("the app is not mounted");
		return root.inert;
	}

	/** A restart looks for pending work again on each zero-delay tick, so tick
	 *  the clock until it asks the backend to prepare. */
	async untilRestartBegins(): Promise<void> {
		const before = this.host.count("updates_prepare");
		for (let look = 0; look < 10; look += 1) {
			this.clock.advanceBy(0);
			await this.settle();
			if (this.host.count("updates_prepare") > before) return;
		}
		throw new Error("The restart never asked the backend to prepare.");
	}

	async advanceFetches(count: number): Promise<void> {
		for (let i = 0; i < count; i += 1) {
			this.clock.advanceBy(60_000);
			await this.settle();
		}
	}

	private tabs(): HTMLElement[] {
		const strip = screen.getByRole("tablist", { name: "Repository tabs" });

		return within(strip).getAllByRole("tab");
	}

	teardown(): void {
		cleanup();
		this.host.dispose();
		restoreDomPolyfills();
	}
}

function nameOf(tab: HTMLElement): string {
	return tab.textContent?.trim() ?? "";
}
