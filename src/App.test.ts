import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { makeCommit } from "./__tests__/helpers/factories";
import App from "./App.svelte";

// Stub OffscreenCanvas for jsdom — text-measure.ts uses it via CommitGraph
if (typeof globalThis.OffscreenCanvas === "undefined") {
	globalThis.OffscreenCanvas = class {
		constructor(
			public width: number,
			public height: number,
		) {}
		getContext() {
			return {
				font: "",
				measureText: () => ({ width: 50 }),
			};
		}
	} as unknown as typeof OffscreenCanvas;
}

if (typeof Element.prototype.scrollTo === "undefined") {
	Element.prototype.scrollTo = () => {};
}

if (typeof Element.prototype.scrollIntoView === "undefined") {
	Element.prototype.scrollIntoView = () => {};
}

// All Tauri module mocks — declared locally for proper vi.mock hoisting
vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
	open: vi.fn(),
	ask: vi.fn().mockResolvedValue(false),
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/api/path", () => ({
	homeDir: vi.fn().mockResolvedValue("/Users/test"),
}));

vi.mock("@tauri-apps/api/event", () => ({
	listen: vi.fn().mockResolvedValue(() => {}),
}));

vi.mock("@tauri-apps/api/webview", () => ({
	getCurrentWebview: vi.fn().mockReturnValue({
		setZoom: vi.fn().mockResolvedValue(undefined),
	}),
}));

vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: vi.fn().mockReturnValue({
		onResized: vi.fn().mockResolvedValue(() => {}),
		onMoved: vi.fn().mockResolvedValue(() => {}),
		onFocusChanged: vi.fn().mockResolvedValue(() => {}),
		isMaximized: vi.fn().mockResolvedValue(false),
		isFullscreen: vi.fn().mockResolvedValue(false),
		isFocused: vi.fn().mockResolvedValue(true),
	}),
}));

vi.mock("@tauri-apps/api/menu", () => ({
	Menu: {
		new: vi.fn().mockResolvedValue({
			popup: vi.fn().mockResolvedValue(undefined),
		}),
	},
	MenuItem: { new: vi.fn().mockResolvedValue({}) },
	CheckMenuItem: { new: vi.fn().mockResolvedValue({}) },
	PredefinedMenuItem: { new: vi.fn().mockResolvedValue({}) },
	Submenu: { new: vi.fn().mockResolvedValue({}) },
}));

vi.mock("@tauri-apps/plugin-window-state", () => ({}));

vi.mock("sortablejs", () => {
	const mockInstance = { destroy: vi.fn(), option: vi.fn() };
	const MockSortable = vi.fn().mockImplementation(() => mockInstance);
	(MockSortable as unknown as Record<string, unknown>).create = vi
		.fn()
		.mockReturnValue(mockInstance);
	return { default: MockSortable };
});

const mockInvoke = vi.mocked(invoke);

const REPO_A = "/repo/A";
const REPO_B = "/repo/B";

const prefs: Record<string, unknown> = {};

function graphPathsRequested(): string[] {
	return mockInvoke.mock.calls
		.filter(([cmd]) => cmd === "get_commit_graph")
		.map(([, args]) => (args as { path: string }).path);
}

// jsdom inherits custom properties but never substitutes var(), so the header
// cell's width is resolved here the way the engine would resolve it.
function refHeaderWidth(container: HTMLElement): string | undefined {
	const cell = container.querySelector<HTMLElement>(
		"[data-testid=column-header] > [data-column=ref]",
	);
	if (!cell) return undefined;
	const width = getComputedStyle(cell).width;
	const reference = /^var\((--[\w-]+)\)$/.exec(width);
	if (!reference) return width;
	return getComputedStyle(cell).getPropertyValue(reference[1]).trim();
}

describe("App", () => {
	beforeEach(() => {
		for (const key of Object.keys(prefs)) delete prefs[key];
		prefs.open_tabs = [{ id: "tab-1", repoPath: REPO_A, repoName: "A" }];
		prefs.active_tab_id = "tab-1";
		prefs.recent_repos = [
			{ name: "A", path: REPO_A },
			{ name: "B", path: REPO_B },
		];

		mockInvoke.mockReset();
		mockInvoke.mockImplementation(baseInvoke);
	});

	/** Every command the app issues on load, answered the same way for both
	 *  repositories. A test that cares about one command overrides that one and
	 *  delegates the rest here. */
	function baseInvoke(cmd: string, args?: unknown) {
		switch (cmd) {
			case "prefs_get":
				return Promise.resolve(prefs[(args as { key: string }).key] ?? null);
			case "prefs_set": {
				const { key, value } = args as { key: string; value: unknown };
				prefs[key] = value;
				return Promise.resolve(undefined);
			}
			case "prefs_open_tabs":
				return Promise.resolve({
					writer: 1,
					tabs: prefs.open_tabs ?? null,
					tabGroups: prefs.tab_groups ?? null,
					activeTabId: prefs.active_tab_id ?? null,
				});
			case "prefs_set_tabs": {
				const { tabs, tabGroups, activeTabId } = args as {
					tabs: unknown;
					tabGroups: unknown;
					activeTabId: unknown;
				};
				prefs.open_tabs = tabs;
				prefs.tab_groups = tabGroups;
				prefs.active_tab_id = activeTabId;
				return Promise.resolve(undefined);
			}
			case "get_commit_graph":
				return Promise.resolve({
					commits: [
						makeCommit({
							oid: "a-head",
							parent_oids: ["a-parent"],
							is_head: true,
							in_head_chain: true,
						}),
					],
					max_columns: 1,
					checked: true,
					revision: 1,
				});
			case "get_commit_stats":
				return Promise.resolve({});
			case "list_refs":
				return Promise.resolve({
					local: [],
					remote: [],
					tags: [],
					stashes: [],
				});
			case "get_operation_state":
				return Promise.resolve({
					op_type: "None",
					source_branch: null,
					target_branch: null,
					onto_oid: null,
					progress: null,
					rebase_message: null,
					commit: null,
				});
			case "get_push_target":
				return Promise.resolve({ remote: "origin", branch: "main" });
			case "get_status":
				return Promise.resolve({
					unstaged: [],
					staged: [],
					conflicted: [],
				});
			case "get_dirty_counts":
				return Promise.resolve({ staged: 0, unstaged: 0, conflicted: 0 });
			case "check_undo_available":
				return Promise.resolve(true);
			case "head_oid":
				return Promise.resolve("a-head");
			case "undo_commit":
				return Promise.resolve({
					head_oid: "a-parent",
					undone_oid: "a-head",
				});
			case "list_stashes":
				return Promise.resolve([]);
			case "list_macs":
				return Promise.resolve({ kind: "no_tailscale" });
			default:
				return Promise.resolve(undefined);
		}
	}

	describe("pane shortcuts", () => {
		const history = [
			makeCommit({ oid: "oid-3", summary: "third commit" }),
			makeCommit({ oid: "oid-2", summary: "second commit" }),
			makeCommit({ oid: "oid-1", summary: "first commit" }),
		];

		function detailOf(oid: string) {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary: `commit ${oid}`,
				body: null,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: [],
			};
		}

		function commitDetailsRequested(): string[] {
			return mockInvoke.mock.calls
				.filter(([cmd]) => cmd === "get_commit_detail")
				.map(([, args]) => (args as { oid: string }).oid);
		}

		function rightPaneOf(container: HTMLElement): HTMLElement {
			const panes = container.querySelectorAll<HTMLElement>(
				'main > div > div[style*="width"]',
			);
			return panes[panes.length - 1];
		}

		beforeEach(() => {
			mockInvoke.mockImplementation((cmd: string, args?: unknown) => {
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits: history,
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					case "get_commit_detail":
						return Promise.resolve(detailOf((args as { oid: string }).oid));
					case "list_commit_files":
						return Promise.resolve([]);
					default:
						return baseInvoke(cmd, args);
				}
			});
		});

		it("collapses the right pane on Cmd+K and leaves a mid-history selection where it is", async () => {
			const { container, findAllByTestId } = render(App);
			const rows = await findAllByTestId("commit-row");
			await fireEvent.click(rows[1]);
			await waitFor(() => expect(commitDetailsRequested()).toEqual(["oid-2"]));

			window.dispatchEvent(
				new KeyboardEvent("keydown", { key: "k", metaKey: true }),
			);
			await waitFor(() =>
				expect(rightPaneOf(container).style.width).toBe("0px"),
			);

			expect(commitDetailsRequested()).toEqual(["oid-2"]);
		});

		it.each(["j", "k"])(
			"leaves Ctrl+%s to a focused text field on macOS",
			async (key) => {
				const platform = vi
					.spyOn(navigator, "platform", "get")
					.mockReturnValue("MacIntel");
				onTestFinished(() => platform.mockRestore());
				const { container, findAllByTestId } = render(App);
				await findAllByTestId("commit-row");
				const field = document.createElement("textarea");
				container.append(field);
				field.focus();

				const typed = field.dispatchEvent(
					new KeyboardEvent("keydown", {
						key,
						ctrlKey: true,
						bubbles: true,
						cancelable: true,
					}),
				);

				expect(typed).toBe(true);
			},
		);

		it.each([
			["Cmd+K in a text field on macOS", "MacIntel", { metaKey: true }, true],
			["Ctrl+K in a text field off macOS", "Win32", { ctrlKey: true }, true],
			[
				"Ctrl+K with no text field focused on macOS",
				"MacIntel",
				{ ctrlKey: true },
				false,
			],
		])("collapses the right pane on %s", async (_, os, modifier, inField) => {
			const platform = vi
				.spyOn(navigator, "platform", "get")
				.mockReturnValue(os);
			onTestFinished(() => platform.mockRestore());
			const { container, findAllByTestId } = render(App);
			await findAllByTestId("commit-row");
			const target = inField ? document.createElement("textarea") : window;
			if (target instanceof HTMLTextAreaElement) {
				container.append(target);
				target.focus();
			}

			target.dispatchEvent(
				new KeyboardEvent("keydown", { key: "k", bubbles: true, ...modifier }),
			);

			await waitFor(() =>
				expect(rightPaneOf(container).style.width).toBe("0px"),
			);
		});

		it("collapses the left pane on Cmd+J and leaves a mid-history selection where it is", async () => {
			const { container, findAllByTestId } = render(App);
			const rows = await findAllByTestId("commit-row");
			await fireEvent.click(rows[1]);
			await waitFor(() => expect(commitDetailsRequested()).toEqual(["oid-2"]));

			window.dispatchEvent(
				new KeyboardEvent("keydown", { key: "j", metaKey: true }),
			);
			await waitFor(() =>
				expect(
					container.querySelector<HTMLElement>(
						'main > div > div[style*="width"]',
					)?.style.width,
				).toBe("0px"),
			);

			expect(commitDetailsRequested()).toEqual(["oid-2"]);
		});
	});

	it("gives a recent repository the column widths stored for every repository before they were per repository at launch, before any repository is open", async () => {
		prefs.open_tabs = [{ id: "tab-1", repoPath: null, repoName: "" }];
		prefs.column_widths = { ref: 200 };
		prefs.resized_columns = ["ref"];

		render(App);

		await waitFor(() =>
			expect(prefs[`column_user_widths:${REPO_B}`]).toEqual({ ref: 200 }),
		);
	});

	it("opens a repository at the column widths stored for every repository before they were per repository", async () => {
		prefs.column_widths = { ref: 200 };
		prefs.resized_columns = ["ref"];

		const { container } = render(App);

		await waitFor(() => expect(refHeaderWidth(container)).toBe(`${200}px`));
	});

	it("hands the arrow keys to the commit list of the tab Ctrl+Tab shows", async () => {
		prefs.open_tabs = [
			{ id: "tab-1", repoPath: REPO_A, repoName: "A" },
			{ id: "tab-2", repoPath: REPO_B, repoName: "B" },
		];
		const { container } = render(App);
		const shownCommitList = () =>
			[
				...container.querySelectorAll<HTMLElement>(
					'[role="listbox"][aria-multiselectable="true"]',
				),
			].find((list) => !list.closest(".invisible"));
		const left = await waitFor(() => {
			const list = shownCommitList();
			if (!list) throw new Error("no commit list shown");
			return list;
		});
		left.focus();

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Tab", ctrlKey: true }),
		);

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
		await waitFor(() => {
			const shown = shownCommitList();
			expect(shown).not.toBe(left);
			expect(document.activeElement).toBe(shown);
		});
	});

	// Known flake: this test has expired its 1 008 ms `waitFor` deadline under
	// contention without the application being broken. If it fails, read the
	// archived TRUNK-62 (backlog/archive/tasks/trunk-62*) before investigating,
	// since it records what is already ruled out, including that raising this
	// deadline is not the fix.
	it("loads the new repository's graph when a tab swaps repositories in place", async () => {
		const { getByText } = render(App);
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
	});

	it("drops a pending redo when a tab swaps repositories in place", async () => {
		const { getByLabelText, getByText } = render(App);
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		const undo = await waitFor(() => getByLabelText("Undo"));
		await waitFor(() => expect(undo).not.toBeDisabled());
		undo.click();
		await waitFor(() => expect(getByLabelText("Redo")).not.toBeDisabled());

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(getByLabelText("Redo")).toBeDisabled());
	});

	// The pull never settles here, which is the point: its in-flight flag belongs
	// to the outgoing repository. Carried across, it disables the incoming
	// repository's Pull and Push with nothing left to turn them back on.
	it("leaves the incoming repository's remote controls usable after swapping mid-pull", async () => {
		mockInvoke.mockImplementation((cmd: string, args?: unknown) => {
			if (cmd === "git_pull") return new Promise<never>(() => {});
			return baseInvoke(cmd, args);
		});

		const { getByLabelText, getByText } = render(App);
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		const pull = await waitFor(() => getByLabelText("Pull"));
		await waitFor(() => expect(pull).not.toBeDisabled());
		pull.click();
		await waitFor(() =>
			expect(getByLabelText("Pull")).toHaveAttribute("aria-busy", "true"),
		);

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
		await waitFor(() =>
			expect(getByLabelText("Pull")).not.toHaveAttribute("aria-busy"),
		);
		expect(getByLabelText("Pull")).not.toBeDisabled();
		expect(getByLabelText("Push")).not.toBeDisabled();
	});
});
