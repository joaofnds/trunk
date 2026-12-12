import { invoke } from "@tauri-apps/api/core";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import RepoView from "../__tests__/helpers/controlled-repo-view.svelte";
import { makeCommit } from "../__tests__/helpers/factories.js";
import { reportWidthOf } from "../__tests__/helpers/fake-resize-observer.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub";
import { drainReplies } from "../__tests__/helpers/repo-view-host.js";
import { aReview } from "../__tests__/helpers/review-fixture.js";
import { aSessionCommit } from "../__tests__/helpers/session-commit-fixture.js";
import { aThread } from "../__tests__/helpers/thread-fixture.js";
import { REPO_CHANGE_DELAY_MS } from "../lib/coalesced-task.js";
import { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import {
	disablePerf,
	enablePerf,
	flushPerf,
	type PerfSink,
} from "../lib/perf.js";
import {
	createRemoteState,
	type RemoteState,
} from "../lib/remote-state.svelte.js";
import { SCHEDULER } from "../lib/scheduler.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import type {
	CommitDetail as CommitDetailType,
	DiffRequestOptions,
	FileDiff,
	ThreadState,
} from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import { COMMIT_READ_MOMENT_MS } from "./RepoView.svelte";

// Stub OffscreenCanvas for jsdom — used by text-measure.ts (measureTextWidth) via CommitGraph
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

// Stub Element.scrollTo for jsdom — VirtualList uses viewport.scrollTo()
if (typeof Element.prototype.scrollTo === "undefined") {
	Element.prototype.scrollTo = () => {};
}

// jsdom lays nothing out, so it has no scrollIntoView for the review panel to
// call when it brings back the thread a jump to code left from.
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

// Captured so a test can drive the watcher's `repo-changed` path; the suite
// otherwise never fires one.
const eventHandlers = new Map<
	string,
	Array<(event: { payload: unknown }) => void>
>();
vi.mock("@tauri-apps/api/event", () => ({
	listen: vi.fn(
		(name: string, handler: (event: { payload: unknown }) => void) => {
			const registered = eventHandlers.get(name) ?? [];
			registered.push(handler);
			eventHandlers.set(name, registered);
			return Promise.resolve(() => {});
		},
	),
}));

/** The graph stays mounted, unseen, under a pane that covers it. */
function graphIsCovered(): boolean {
	const rows = screen.queryAllByTestId("commit-row");
	return (
		rows.length > 0 && rows.every((row) => row.closest(".invisible") !== null)
	);
}

function graphIsShown(): boolean {
	const rows = screen.queryAllByTestId("commit-row");
	return (
		rows.length > 0 && rows.every((row) => row.closest(".invisible") === null)
	);
}

function fireRepoChanged(
	repo: string,
	paths: string[],
	extra: { refs_only?: boolean; graph_revision?: number } = {},
): void {
	const registered = eventHandlers.get("repo-changed") ?? [];
	if (registered.length === 0) throw new Error("no repo-changed listener");
	for (const handler of registered)
		handler({ payload: { repo, paths, ...extra } });
}

function fireReviewsChanged(canonicalPath: string): void {
	const registered = eventHandlers.get("reviews-changed") ?? [];
	if (registered.length === 0) throw new Error("no reviews-changed listener");
	for (const handler of registered) handler({ payload: canonicalPath });
}

vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: vi.fn().mockReturnValue({
		onResized: vi.fn().mockResolvedValue(() => {}),
		onMoved: vi.fn().mockResolvedValue(() => {}),
		isMaximized: vi.fn().mockResolvedValue(false),
		isFullscreen: vi.fn().mockResolvedValue(false),
	}),
}));

// Capture every menu item's { text -> action }: firing the captured callback IS
// the user picking that entry, and it is the only way a Tauri context menu is
// reachable in jsdom.
const menuActions = new Map<string, () => unknown>();
function getMenuAction(text: string): () => unknown {
	const action = menuActions.get(text);
	if (!action) {
		throw new Error(
			`no menu action captured for "${text}"; captured: ${[...menuActions.keys()].join(", ")}`,
		);
	}
	return action;
}

vi.mock("@tauri-apps/api/menu", () => ({
	Menu: {
		new: vi.fn().mockResolvedValue({
			popup: vi.fn().mockResolvedValue(undefined),
		}),
	},
	MenuItem: {
		new: vi.fn((opts: { text: string; action?: () => unknown }) => {
			if (opts.action) menuActions.set(opts.text, opts.action);
			return Promise.resolve({});
		}),
	},
	CheckMenuItem: { new: vi.fn().mockResolvedValue({}) },
	PredefinedMenuItem: { new: vi.fn().mockResolvedValue({}) },
	Submenu: { new: vi.fn().mockResolvedValue({}) },
}));

vi.mock("@tauri-apps/plugin-window-state", () => ({}));

// Mock sortablejs (used by RebaseEditor, which is a child of RepoView)
vi.mock("sortablejs", () => {
	const mockInstance = { destroy: vi.fn(), option: vi.fn() };
	const MockSortable = vi.fn().mockImplementation(() => mockInstance);
	(MockSortable as unknown as Record<string, unknown>).create = vi
		.fn()
		.mockReturnValue(mockInstance);
	return { default: MockSortable };
});

const mockInvoke = vi.mocked(invoke);

function createMockRemoteState(): RemoteState {
	return createRemoteState();
}

function holdLazyModule(path: string, label: string) {
	const request = Promise.withResolvers<{ default: typeof Button }>();
	const entered = Promise.withResolvers<void>();
	vi.doMock(path, () => {
		entered.resolve();
		return request.promise;
	});
	onTestFinished(async () => {
		cleanup();
		request.resolve({ default: Button });
		await vi.dynamicImportSettled();
		vi.doUnmock(path);
		// Finish the queued unmock before the next test starts concurrent imports.
		await vi.importActual(path);
	});
	const pending = async () => {
		await screen.findByText(`Opening ${label}…`);
		await entered.promise;
	};
	const fails = () => request.reject(new Error(`${label} unavailable`));
	return {
		requested: entered.promise,
		fails,
		pending,
		failed: async () => {
			await pending();
			fails();
			await screen.findByText(`Could not load ${label}.`);
		},
		expectCancelled: () => {
			expect(screen.queryByText(`Opening ${label}…`)).toBeNull();
			expect(screen.queryByText(`Could not load ${label}.`)).toBeNull();
		},
	};
}

describe("RepoView", () => {
	afterEach(restoreLayout);

	beforeEach(() => {
		// The diff views render through a virtual list, which mounts no rows at
		// all against jsdom's zero-height viewport.
		stubLayout({ width: 900, height: 400 });
		eventHandlers.clear();
		menuActions.clear();
		mockInvoke.mockReset();
		mockInvoke.mockImplementation((cmd: string) => {
			switch (cmd) {
				case "get_commit_graph":
					return Promise.resolve({
						commits: [],
						max_columns: 0,
						revision: 1,
						checked: true,
					});
				case "get_commit_stats":
					return Promise.resolve({});
				case "get_commit_detail":
					return Promise.reject("commit not found");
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
					return Promise.resolve({
						staged: 0,
						unstaged: 0,
						conflicted: 0,
					});
				case "list_stashes":
					return Promise.resolve([]);
				case "get_review_snapshots":
					return Promise.resolve({
						working_tree_snapshot: null,
						index_snapshot: null,
					});
				case "list_session_comments":
				case "list_session_commits":
				case "resolve_session_comments":
					return Promise.resolve([]);
				default:
					return Promise.resolve(undefined);
			}
		});
	});

	it("renders without crashing", () => {
		const { container } = render(RepoView, {
			props: {
				repoPath: "/test/repo",
				remoteState: createMockRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: vi.fn(),
				onleftpanecollapsedchange: vi.fn(),
				onrightpanecollapsedchange: vi.fn(),
				onleftpanewidthchange: vi.fn(),
				onrightpanewidthchange: vi.fn(),
				onleavereview: vi.fn(),
			},
		});
		expect(container).toBeTruthy();
		// RepoView renders a <main> element as the top-level orchestrator
		expect(container.querySelector("main")).toBeTruthy();
	});

	it("renders BranchSidebar in left pane", () => {
		const { container } = render(RepoView, {
			props: {
				repoPath: "/test/repo",
				remoteState: createMockRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: vi.fn(),
				onleftpanecollapsedchange: vi.fn(),
				onrightpanecollapsedchange: vi.fn(),
				onleftpanewidthchange: vi.fn(),
				onrightpanewidthchange: vi.fn(),
				onleavereview: vi.fn(),
			},
		});
		// BranchSidebar renders as <aside>, verify it exists
		expect(container.querySelector("aside")).toBeTruthy();
	});

	it("calls get_dirty_counts on mount", async () => {
		render(RepoView, {
			props: {
				repoPath: "/test/repo",
				remoteState: createMockRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: vi.fn(),
				onleftpanecollapsedchange: vi.fn(),
				onrightpanecollapsedchange: vi.fn(),
				onleftpanewidthchange: vi.fn(),
				onrightpanewidthchange: vi.fn(),
				onleavereview: vi.fn(),
			},
		});
		await vi.waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("get_dirty_counts", {
				path: "/test/repo",
			});
		});
	});

	it("hides left pane when collapsed", () => {
		const { container } = render(RepoView, {
			props: {
				repoPath: "/test/repo",
				remoteState: createMockRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: true,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: vi.fn(),
				onleftpanecollapsedchange: vi.fn(),
				onrightpanecollapsedchange: vi.fn(),
				onleftpanewidthchange: vi.fn(),
				onrightpanewidthchange: vi.fn(),
				onleavereview: vi.fn(),
			},
		});
		// When collapsed, the left pane div should have width: 0
		const leftPane = container.querySelector(
			'main > div > div[style*="width"]',
		);
		expect(leftPane).toBeTruthy();
		expect((leftPane as HTMLElement).style.width).toBe("0px");
	});

	function renderWithPanes(panes: {
		leftPaneWidth?: number;
		rightPaneWidth?: number;
		leftPaneCollapsed?: boolean;
		rightPaneCollapsed?: boolean;
		reviewActive?: boolean;
	}) {
		const changes: string[] = [];
		const view = render(RepoView, {
			props: {
				...baseProps(createMockRemoteState()),
				...panes,
				onleftpanewidthchange: (width) => {
					changes.push(`left width ${width}`);
					void view.rerender({ leftPaneWidth: width });
				},
				onrightpanewidthchange: (width) => {
					changes.push(`right width ${width}`);
					void view.rerender({ rightPaneWidth: width });
				},
				onleftpanecollapsedchange: (collapsed) => {
					changes.push(`left collapsed ${collapsed}`);
					void view.rerender({ leftPaneCollapsed: collapsed });
				},
				onrightpanecollapsedchange: (collapsed) => {
					changes.push(`right collapsed ${collapsed}`);
					void view.rerender({ rightPaneCollapsed: collapsed });
				},
			},
		});

		return changes;
	}

	async function drag(handle: HTMLElement, from: number, to: number) {
		await fireEvent.mouseDown(handle, { clientX: from });
		await fireEvent.mouseMove(window, { clientX: to });
		await fireEvent.mouseUp(window);
	}

	it("widens the sidebar by a step when its divider takes ArrowRight", async () => {
		const changes = renderWithPanes({ leftPaneWidth: 200 });

		await fireEvent.keyDown(
			screen.getByRole("slider", { name: "Resize sidebar" }),
			{ key: "ArrowRight" },
		);

		expect(changes).toEqual(["left width 208"]);
	});

	it("narrows the detail pane by a step when its divider takes ArrowRight", async () => {
		const changes = renderWithPanes({ rightPaneWidth: 300 });

		await fireEvent.keyDown(
			screen.getByRole("slider", { name: "Resize detail pane" }),
			{ key: "ArrowRight" },
		);

		expect(changes).toEqual(["right width 292"]);
	});

	it.each([
		{ pane: "sidebar", key: "ArrowRight", widest: "left width 600" },
		{ pane: "detail pane", key: "ArrowLeft", widest: "right width 700" },
	])(
		"stops the $pane at the width a drag stops it at",
		async ({ pane, key, widest }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 596,
				rightPaneWidth: 696,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key },
			);

			expect(changes).toContain(widest);
		},
	);

	it.each([
		{ pane: "sidebar", key: "ArrowLeft", collapsed: "left collapsed true" },
		{
			pane: "detail pane",
			key: "ArrowRight",
			collapsed: "right collapsed true",
		},
	])(
		"collapses the $pane when a step takes it under the width a drag collapses it at",
		async ({ pane, key, collapsed }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 84,
				rightPaneWidth: 204,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key },
			);

			expect(changes).toEqual([collapsed]);
		},
	);

	it.each([
		{ pane: "sidebar", key: "ArrowLeft" },
		{ pane: "detail pane", key: "ArrowRight" },
	])(
		"keeps the focus on the $pane's divider when a step collapses the pane",
		async ({ pane, key }) => {
			renderWithPanes({ leftPaneWidth: 84, rightPaneWidth: 204 });
			const divider = screen.getByRole("slider", { name: `Resize ${pane}` });
			divider.focus();

			await fireEvent.keyDown(divider, { key });

			expect(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
			).toHaveFocus();
		},
	);

	it.each([
		{ pane: "sidebar", collapsed: ["left collapsed true"] },
		{ pane: "detail pane", collapsed: ["right collapsed true"] },
	])(
		"collapses the open $pane on Enter on its divider",
		async ({ pane, collapsed }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key: "Enter" },
			);

			expect(changes).toEqual(collapsed);
		},
	);

	it.each(["sidebar", "detail pane"])(
		"keeps the focus on the %s's divider when Enter collapses the pane",
		async (pane) => {
			renderWithPanes({ leftPaneWidth: 200, rightPaneWidth: 300 });
			const divider = screen.getByRole("slider", { name: `Resize ${pane}` });
			divider.focus();

			await fireEvent.keyDown(divider, { key: "Enter" });

			const collapsed = screen.getByRole("slider", { name: `Resize ${pane}` });
			expect(collapsed).toHaveAttribute("aria-valuenow", "0");
			expect(collapsed).toHaveFocus();
		},
	);

	it.each([
		{ pane: "sidebar", reopened: ["left collapsed false"] },
		{ pane: "detail pane", reopened: ["right collapsed false"] },
	])(
		"reopens a collapsed $pane at the width it had on Enter on its divider",
		async ({ pane, reopened }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
				leftPaneCollapsed: true,
				rightPaneCollapsed: true,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key: "Enter" },
			);

			expect(changes).toEqual(reopened);
		},
	);

	it.each([
		{
			pane: "sidebar",
			key: "ArrowRight",
			reopened: ["left collapsed false", "left width 80"],
		},
		{
			pane: "detail pane",
			key: "ArrowLeft",
			reopened: ["right collapsed false", "right width 200"],
		},
	])(
		"reopens a collapsed $pane at its floor on a widening step",
		async ({ pane, key, reopened }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
				leftPaneCollapsed: true,
				rightPaneCollapsed: true,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key },
			);

			expect(changes).toEqual(reopened);
		},
	);

	it.each([
		{ pane: "sidebar", key: "ArrowLeft" },
		{ pane: "detail pane", key: "ArrowRight" },
	])(
		"leaves a collapsed $pane collapsed when a step would narrow it",
		async ({ pane, key }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
				leftPaneCollapsed: true,
				rightPaneCollapsed: true,
			});

			await fireEvent.keyDown(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				{ key },
			);

			expect(changes).toEqual([]);
		},
	);

	it.each([
		{ pane: "sidebar", to: 1500, widest: "left width 600" },
		{ pane: "detail pane", to: 500, widest: "right width 700" },
	])(
		"stops a drag of the $pane at its widest",
		async ({ pane, to, widest }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});

			await drag(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				1000,
				to,
			);

			expect(changes).toContain(widest);
		},
	);

	it.each([
		{
			pane: "sidebar",
			to: 879,
			collapsed: ["left collapsed true", "left width 200"],
		},
		{
			pane: "detail pane",
			to: 1101,
			collapsed: ["right collapsed true", "right width 300"],
		},
	])(
		"collapses the $pane when a drag leaves it narrower than its floor",
		async ({ pane, to, collapsed }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});

			await drag(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				1000,
				to,
			);

			expect(changes).toEqual(collapsed);
		},
	);

	it.each([
		{ pane: "sidebar", through: [882, 800], kept: "left width 200" },
		{ pane: "detail pane", through: [1098, 1300], kept: "right width 300" },
	])(
		"keeps the width the $pane had when a drag closes it, to reopen at",
		async ({ pane, through, kept }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});
			const handle = screen.getByRole("slider", { name: `Resize ${pane}` });

			await fireEvent.mouseDown(handle, { clientX: 1000 });
			for (const clientX of through)
				await fireEvent.mouseMove(window, { clientX });
			await fireEvent.mouseUp(window);

			expect(changes.at(-1)).toBe(kept);
		},
	);

	it.each([
		{ pane: "sidebar", key: "ArrowLeft", kept: "left width 94" },
		{ pane: "detail pane", key: "ArrowRight", kept: "right width 214" },
	])(
		"keeps the width the $pane had when steps close it, to reopen at",
		async ({ pane, key, kept }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 94,
				rightPaneWidth: 214,
			});
			const handle = screen.getByRole("slider", { name: `Resize ${pane}` });

			await fireEvent.keyDown(handle, { key });
			await fireEvent.keyDown(handle, { key });

			expect(changes.at(-1)).toBe(kept);
		},
	);

	it("reopens the detail pane at its width after a drag opens it and closes it again", async () => {
		const changes = renderWithPanes({
			rightPaneWidth: 300,
			rightPaneCollapsed: true,
		});
		const handle = screen.getByRole("slider", { name: "Resize detail pane" });

		await fireEvent.mouseDown(handle, { clientX: 1000 });
		await fireEvent.mouseMove(window, { clientX: 900 });
		await fireEvent.mouseMove(window, { clientX: 1000 });
		await fireEvent.mouseUp(window);

		expect(changes.at(-1)).toBe("right width 300");
	});

	it("lets go of the focus in the detail pane when it collapses", async () => {
		renderWithPanes({ rightPaneWidth: 204 });
		const [field] = await screen.findAllByPlaceholderText(
			"Description (optional)",
		);
		field.focus();

		await fireEvent.keyDown(
			screen.getByRole("slider", { name: "Resize detail pane" }),
			{ key: "ArrowRight" },
		);

		expect(document.activeElement).not.toBe(field);
	});

	it("lets go of the focus in the sidebar when it collapses", async () => {
		renderWithPanes({ leftPaneWidth: 84 });
		const filter = await screen.findByRole("textbox", {
			name: "Filter branches, tags, stashes",
		});
		filter.focus();

		await fireEvent.keyDown(
			screen.getByRole("slider", { name: "Resize sidebar" }),
			{ key: "ArrowLeft" },
		);

		expect(document.activeElement).not.toBe(filter);
	});

	it.each([
		{
			pane: "sidebar",
			to: 1080,
			reopened: ["left collapsed false", "left width 80"],
		},
		{
			pane: "detail pane",
			to: 800,
			reopened: ["right collapsed false", "right width 200"],
		},
	])(
		"reopens a collapsed $pane when a drag takes it to its floor",
		async ({ pane, to, reopened }) => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
				leftPaneCollapsed: true,
				rightPaneCollapsed: true,
			});

			await drag(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				1000,
				to,
			);

			expect(changes).toEqual(reopened);
		},
	);

	it.each([
		{ pane: "sidebar", to: 1040, key: "left_pane_width", value: 240 },
		{ pane: "detail pane", to: 960, key: "right_pane_width", value: 340 },
	])(
		"stores the width a drag left the $pane at when it is released",
		async ({ pane, to, key, value }) => {
			renderWithPanes({ leftPaneWidth: 200, rightPaneWidth: 300 });

			await drag(
				screen.getByRole("slider", { name: `Resize ${pane}` }),
				1000,
				to,
			);

			expect(mockInvoke).toHaveBeenCalledWith("prefs_set", { key, value });
		},
	);

	describe("in a row the app has measured", () => {
		// Reports the main row at a width the test sets, and nothing else, so
		// the virtual lists keep the observer they get everywhere else.
		function observeRowAt(width: number) {
			const row = reportWidthOf((target) => target.tagName === "MAIN", width);

			return {
				resize: async (next: number) => {
					row.resize(next);
					await tick();
				},
			};
		}

		function sliderValue(pane: string) {
			return screen
				.getByRole("slider", { name: `Resize ${pane}` })
				.getAttribute("aria-valuenow");
		}

		function sliderMax(pane: string) {
			return screen
				.getByRole("slider", { name: `Resize ${pane}` })
				.getAttribute("aria-valuemax");
		}

		afterEach(() => {
			vi.unstubAllGlobals();
		});

		it("stops a drag of the detail pane where the center would go under its floor", async () => {
			observeRowAt(1280);
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});
			await tick();

			await drag(
				screen.getByRole("slider", { name: "Resize detail pane" }),
				1000,
				0,
			);

			expect(changes).toEqual(["right width 680"]);
		});

		it("stops a drag of the sidebar where the center would go under its floor", async () => {
			observeRowAt(1280);
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				rightPaneWidth: 300,
			});
			await tick();

			await drag(
				screen.getByRole("slider", { name: "Resize sidebar" }),
				1000,
				1500,
			);

			expect(changes).toEqual(["left width 580"]);
		});

		describe("when the window is too narrow for the panes as set", () => {
			it("narrows both panes so the center keeps its floor", async () => {
				observeRowAt(830);

				renderWithPanes({ leftPaneWidth: 280, rightPaneWidth: 300 });
				await tick();

				expect([sliderValue("sidebar"), sliderValue("detail pane")]).toEqual([
					"180",
					"250",
				]);
			});

			it("draws the panes at the widths the user set once the window widens", async () => {
				const row = observeRowAt(830);
				renderWithPanes({ leftPaneWidth: 280, rightPaneWidth: 300 });
				await tick();

				await row.resize(1280);

				expect([sliderValue("sidebar"), sliderValue("detail pane")]).toEqual([
					"280",
					"300",
				]);
			});

			it("keeps the widths the user set through a press on a divider that moves nothing", async () => {
				const row = observeRowAt(830);
				renderWithPanes({ leftPaneWidth: 280, rightPaneWidth: 300 });
				await tick();
				const divider = screen.getByRole("slider", { name: "Resize sidebar" });
				await fireEvent.mouseDown(divider, { clientX: 1000 });
				await fireEvent.mouseUp(window);

				await row.resize(1280);

				expect([sliderValue("sidebar"), sliderValue("detail pane")]).toEqual([
					"280",
					"300",
				]);
			});

			it("keeps the detail pane's width through a step that cannot narrow the collapsed sidebar", async () => {
				const row = observeRowAt(1000);
				renderWithPanes({ leftPaneCollapsed: true, rightPaneWidth: 700 });
				await tick();
				await fireEvent.keyDown(
					screen.getByRole("slider", { name: "Resize sidebar" }),
					{ key: "ArrowLeft" },
				);

				await row.resize(1600);

				expect(sliderValue("detail pane")).toBe("700");
			});

			it("never offers a divider a maximum below its pane's floor", async () => {
				observeRowAt(500);

				renderWithPanes({ leftPaneWidth: 220, rightPaneWidth: 280 });
				await tick();

				expect([sliderMax("sidebar"), sliderMax("detail pane")]).toEqual([
					"80",
					"200",
				]);
			});

			it("keeps the detail pane where it is drawn while the sidebar is dragged", async () => {
				observeRowAt(830);
				renderWithPanes({ leftPaneWidth: 280, rightPaneWidth: 300 });
				await tick();

				await drag(
					screen.getByRole("slider", { name: "Resize sidebar" }),
					1000,
					980,
				);

				expect([sliderValue("sidebar"), sliderValue("detail pane")]).toEqual([
					"160",
					"250",
				]);
			});

			it("stores the width the detail pane is drawn at when the sidebar is dragged", async () => {
				observeRowAt(830);
				renderWithPanes({ leftPaneWidth: 280, rightPaneWidth: 300 });
				await tick();

				await drag(
					screen.getByRole("slider", { name: "Resize sidebar" }),
					1000,
					980,
				);

				expect(mockInvoke).toHaveBeenCalledWith("prefs_set", {
					key: "right_pane_width",
					value: 250,
				});
			});
		});
	});

	it("tells assistive tech each pane's width and the widths it moves between", () => {
		renderWithPanes({ leftPaneWidth: 200, rightPaneWidth: 300 });

		const sidebar = screen.getByRole("slider", { name: "Resize sidebar" });
		const detail = screen.getByRole("slider", { name: "Resize detail pane" });

		expect(sidebar).toHaveAttribute("aria-valuenow", "200");
		expect(sidebar).toHaveAttribute("aria-valuemax", "600");
		expect(detail).toHaveAttribute("aria-valuenow", "300");
		expect(detail).toHaveAttribute("aria-valuemax", "700");
	});

	it("tells assistive tech a collapsed pane is at its narrowest", () => {
		renderWithPanes({ leftPaneCollapsed: true, rightPaneCollapsed: true });

		expect(
			screen.getByRole("slider", { name: "Resize sidebar" }),
		).toHaveAttribute("aria-valuenow", "0");
		expect(
			screen.getByRole("slider", { name: "Resize detail pane" }),
		).toHaveAttribute("aria-valuenow", "0");
	});

	// Review mode is a window of its own: the reviews take the sidebar's place
	// and its width, and nothing stands beside the review on the right.
	describe("in review mode", () => {
		// What a review's counts read once the list read sees its one open thread.
		const oneOpenThread = {
			state: "open",
			thread_count: 1,
			unresolved_count: 1,
		} as const;

		async function flush() {
			await vi.dynamicImportSettled();
			await tick();
		}

		it("puts the reviews where the branches and stashes were", async () => {
			renderWithPanes({ reviewActive: true });

			expect(
				await screen.findByRole("navigation", { name: "Reviews" }),
			).toBeVisible();
			expect(screen.getByTestId("branch-sidebar")).not.toBeVisible();
		});

		it("resizes the reviews with the sidebar's divider", async () => {
			const changes = renderWithPanes({
				leftPaneWidth: 200,
				reviewActive: true,
			});

			await drag(
				screen.getByRole("slider", { name: "Resize sidebar" }),
				1000,
				1040,
			);

			expect(changes).toEqual(["left width 240"]);
		});

		it("takes the reviews away while the sidebar is collapsed", async () => {
			renderWithPanes({ leftPaneCollapsed: true, reviewActive: true });
			await flush();

			expect(screen.queryByRole("navigation", { name: "Reviews" })).toBeNull();
		});

		it("shows no detail pane", async () => {
			renderWithPanes({ rightPaneWidth: 300, reviewActive: true });
			await flush();

			expect(
				screen.queryByRole("slider", { name: "Resize detail pane" }),
			).toBeNull();
		});

		// The graph is not on screen in review mode, so a commit is shown by
		// leaving it.
		it("leaves review mode for the graph to show a commit's header jump", async () => {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const commit = makeCommit({ oid: "oid-1", summary: "the commit" });
			mockInvoke.mockImplementation((cmd, args) => {
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits: [commit],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					case "list_reviews":
						return Promise.resolve([aReview({ id: "r1", title: "r1" })]);
					case "get_active_review":
						return Promise.resolve("r1");
					case "list_session_commits":
						return Promise.resolve([
							aSessionCommit({ oid: commit.oid, summary: "the commit" }),
						]);
					default:
						return base(cmd, args);
				}
			});
			const leaves = vi.fn();
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					reviewActive: true,
					onleavereview: leaves,
				},
			});

			await fireEvent.click(
				await screen.findByRole("button", {
					name: `Jump to commit ${commit.oid.slice(0, 7)}`,
				}),
			);

			expect(leaves).toHaveBeenCalledOnce();
		});

		it("keeps a collapsed detail pane collapsed through a jump to code", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			const changes = renderWithPanes({
				rightPaneCollapsed: true,
				reviewActive: true,
			});

			await fireEvent.click(
				await screen.findByRole("button", { name: "Line 1" }),
			);
			await screen.findByRole("button", { name: "Close diff" });

			expect(changes).not.toContain("right collapsed false");
		});

		it("puts focus back on the thread a jump to code left from", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			renderWithPanes({ reviewActive: true });
			await fireEvent.click(
				await screen.findByRole("button", { name: "Line 1" }),
			);
			await flush();
			// A browser takes focus off the hidden panel by the next frame, long
			// before anyone can press Close. jsdom does it on a timer of its own.
			await waitFor(() => expect(document.body).toHaveFocus());

			await fireEvent.click(
				await screen.findByRole("button", { name: "Close diff" }),
			);
			await flush();

			const threads = screen.getByRole("region", { name: "Review threads" });
			expect(within(threads).getByRole("article")).toHaveFocus();
		});

		it("takes the keys from the commit list when review mode starts", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			const view = render(RepoView, {
				props: { ...baseProps(createMockRemoteState()), reviewActive: false },
			});
			const commitList = (
				await screen.findAllByTestId("commit-row")
			)[0]?.closest<HTMLElement>('[role="listbox"]');
			commitList?.focus();
			expect(commitList).toHaveFocus();

			await view.rerender({ reviewActive: true });
			await flush();

			const threads = screen.getByRole("region", { name: "Review threads" });
			expect(threads.contains(document.activeElement)).toBe(true);
		});

		it("keeps a reply typed on a review that is not active while another review is shown", async () => {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				switch (cmd) {
					case "list_reviews":
						return Promise.resolve([
							aReview({ id: "r1", title: "Active one", ...oneOpenThread }),
							aReview({ id: "r2", title: "Shown one", ...oneOpenThread }),
						]);
					case "get_active_review":
						return Promise.resolve("r1");
					case "list_threads": {
						const reviewId =
							(args as { reviewId?: string } | undefined)?.reviewId ?? "r1";
						return Promise.resolve([
							aThread({ id: `t-${reviewId}`, review_id: reviewId }),
						]);
					}
					case "resolve_threads":
						return Promise.resolve([]);
					default:
						return base(cmd, args);
				}
			});
			renderWithPanes({ reviewActive: true });
			await fireEvent.click(await screen.findByText("Shown one"));
			await flush();
			const reply = (await screen.findByLabelText(
				"Reply",
			)) as HTMLTextAreaElement;
			await fireEvent.input(reply, { target: { value: "half a reply" } });
			await fireEvent.click(screen.getByText("Active one"));
			await flush();

			await fireEvent.click(screen.getByText("Shown one"));
			await flush();

			expect(await screen.findByLabelText("Reply")).toHaveValue("half a reply");
		});

		// Two reviews, each with a thread on new line 1 of the same file of one
		// commit: r1, "Active one", is active, and r2, "Shown one", is not.
		const NOTE_OF: Record<string, string> = {
			r1: "a note on the active review",
			r2: "a note on the review shown",
		};

		function twoReviewsOnOneLine(props: {
			secondArchived: boolean;
			state?: ThreadState;
		}) {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const commit = makeCommit({ oid: "oid-1", summary: "the commit" });
			const detail: CommitDetailType = {
				oid: commit.oid,
				short_oid: commit.short_oid,
				summary: commit.summary,
				body: null,
				message: commit.summary,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: [],
			};
			const file: FileDiff = {
				path: "src/a.ts",
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [
					{
						header: "@@ -1,1 +1,1 @@",
						old_start: 1,
						old_lines: 1,
						new_start: 1,
						new_lines: 1,
						lines: [
							{
								origin: "Add",
								content: "export const a = 1;",
								old_lineno: null,
								new_lineno: 1,
								spans: [],
							},
						],
					},
				],
			};
			const threadOf = (reviewId: string) =>
				aThread({
					id: `t-${reviewId}`,
					review_id: reviewId,
					text: NOTE_OF[reviewId],
					state: props.state ?? "open",
					anchor: {
						commit_oid: commit.oid,
						file_path: file.path,
						source: "Diff",
						side: "New",
						start_line: 1,
						end_line: 1,
					},
				});
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits: [commit],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					case "list_reviews":
						return Promise.resolve([
							aReview({ id: "r1", title: "Active one", ...oneOpenThread }),
							aReview({
								id: "r2",
								title: "Shown one",
								archived: props.secondArchived,
								...oneOpenThread,
							}),
						]);
					case "canonical_repo_path":
						return Promise.resolve("/test/repo");
					case "get_active_review":
						return Promise.resolve("r1");
					case "list_session_commits":
						return Promise.resolve([aSessionCommit({ oid: commit.oid })]);
					case "list_threads":
						return Promise.resolve([
							threadOf((a?.reviewId as string | undefined) ?? "r1"),
						]);
					case "resolve_threads":
						return Promise.resolve([]);
					case "get_commit_detail":
						return Promise.resolve(detail);
					case "list_commit_files":
						return Promise.resolve([file]);
					case "diff_commit_file":
						return Promise.resolve([file]);
					default:
						return base(cmd, args);
				}
			});
		}

		// Enter opens the focused thread's code, and J focuses the only thread.
		async function openThreadWithEnter() {
			await screen.findByRole("button", { name: "Line 1" });
			await fireEvent.keyDown(window, { key: "j" });
			await flush();
			await fireEvent.keyDown(window, { key: "Enter" });
			await flush();
		}

		// The panel's own card is hidden while a diff is open, so once the diff
		// is up the only card on screen is one the diff draws.
		async function cardInTheDiff() {
			await screen.findByRole("button", { name: "Close diff" });
			return screen.getByRole("article");
		}

		// A jump scrolls to its thread in the frame after the diff draws, and frame
		// callbacks run in the order they were asked for.
		function jumpLanded(): Promise<void> {
			return new Promise((resolve) => requestAnimationFrame(() => resolve()));
		}

		async function showReview(title: string) {
			await fireEvent.click(await screen.findByText(title));
			await flush();
		}

		it("draws the thread of a live review that is shown and not active in the diff Enter opens", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			renderWithPanes({ reviewActive: true });
			await showReview("Shown one");

			await openThreadWithEnter();

			expect(await cardInTheDiff()).toHaveTextContent(NOTE_OF.r2);
		});

		it("draws the thread of an archived review that is shown in the diff Enter opens", async () => {
			twoReviewsOnOneLine({ secondArchived: true });
			renderWithPanes({ reviewActive: true });
			await fireEvent.click(
				await screen.findByRole("button", { name: "Archived 1" }),
			);
			await showReview("Shown one");

			await openThreadWithEnter();

			expect(await cardInTheDiff()).toHaveTextContent(NOTE_OF.r2);
		});

		it("draws the active review's threads in the diff Enter opens while it is shown", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			renderWithPanes({ reviewActive: true });

			await openThreadWithEnter();

			expect(await cardInTheDiff()).toHaveTextContent(NOTE_OF.r1);
		});

		it("draws the active review's threads again once review mode ends", async () => {
			twoReviewsOnOneLine({ secondArchived: false });
			const view = render(RepoView, {
				props: { ...baseProps(createMockRemoteState()), reviewActive: true },
			});
			await showReview("Shown one");
			await openThreadWithEnter();

			await view.rerender({ reviewActive: false });
			await flush();

			expect(await cardInTheDiff()).toHaveTextContent(NOTE_OF.r1);
		});

		describe("when a refresh fails to read part of the store", () => {
			const lockedStore = '{"code":"store","message":"database is locked"}';

			beforeEach(_resetToasts);

			function renderOnAScheduler() {
				const scheduler = new FakeScheduler();
				render(RepoView, {
					props: { ...baseProps(createMockRemoteState()), reviewActive: true },
					context: new Map([[SCHEDULER, scheduler]]),
				});
				return scheduler;
			}

			// Resolves once the refresh has failed, which the toast it raises shows.
			async function refreshFailing(cmd: string, scheduler: FakeScheduler) {
				const answering = mockInvoke.getMockImplementation();
				if (!answering) throw new Error("two-review invoke missing");
				mockInvoke.mockImplementation((c, args) =>
					c === cmd ? Promise.reject(lockedStore) : answering(c, args),
				);

				fireReviewsChanged("/test/repo");
				scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
				await flush();

				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						message: expect.stringContaining("database is locked"),
					}),
				);
			}

			it.each(["list_session_commits", "list_reviews"])(
				"keeps the active review's threads in the diff when %s fails",
				async (cmd) => {
					twoReviewsOnOneLine({ secondArchived: false });
					const scheduler = renderOnAScheduler();
					await openThreadWithEnter();

					await refreshFailing(cmd, scheduler);

					expect(await cardInTheDiff()).toHaveTextContent(NOTE_OF.r1);
				},
			);

			it("draws no threads in a picked review's diff when the review list fails", async () => {
				twoReviewsOnOneLine({ secondArchived: false });
				const scheduler = renderOnAScheduler();
				await showReview("Shown one");
				await openThreadWithEnter();

				await refreshFailing("list_reviews", scheduler);

				await screen.findByRole("button", { name: "Close diff" });
				expect(screen.queryByRole("article")).toBeNull();
			});
		});

		it("gives the branches back when review mode ends", async () => {
			const view = render(RepoView, {
				props: { ...baseProps(createMockRemoteState()), reviewActive: true },
			});
			await flush();

			await view.rerender({ reviewActive: false });
			await flush();

			expect(screen.getByTestId("branch-sidebar")).toBeVisible();
			expect(screen.queryByRole("navigation", { name: "Reviews" })).toBeNull();
		});

		it("opens a done thread, which the diff draws folded, when Enter jumps to it", async () => {
			twoReviewsOnOneLine({ secondArchived: false, state: "done" });
			renderWithPanes({ reviewActive: true });
			await fireEvent.click(
				await screen.findByRole("button", { name: "Expand commit" }),
			);
			await flush();
			await fireEvent.click(
				screen.getByRole("button", { name: "Expand file" }),
			);
			await flush();

			await openThreadWithEnter();
			await jumpLanded();

			const card = await cardInTheDiff();
			expect(
				within(card).getByRole("button", { name: "Collapse thread" }),
			).toHaveAttribute("aria-expanded", "true");
		});
	});

	function baseProps(remoteState: RemoteState) {
		return {
			repoPath: "/test/repo",
			remoteState,
			leftPaneWidth: 200,
			leftPaneCollapsed: false,
			rightPaneWidth: 300,
			rightPaneCollapsed: false,
			tabActive: true,
			windowFocused: false,
			reviewActive: false,
			onreviewpanelshowingchange: vi.fn(),
			onleftpanecollapsedchange: vi.fn(),
			onrightpanecollapsedchange: vi.fn(),
			onleftpanewidthchange: vi.fn(),
			onrightpanewidthchange: vi.fn(),
			onleavereview: vi.fn(),
		};
	}

	it("honors the selected filter on normal commit notes", async () => {
		const base = mockInvoke.getMockImplementation();
		if (!base) throw new Error("base invoke implementation missing");
		const commit = makeCommit({ oid: "oid-1", summary: "commit oid-1" });
		const detail: CommitDetailType = {
			oid: commit.oid,
			short_oid: commit.short_oid,
			summary: commit.summary,
			body: null,
			message: commit.summary,
			author_name: "Test",
			author_email: "test@test.com",
			author_timestamp: 0,
			committer_name: "Test",
			committer_email: "test@test.com",
			committer_timestamp: 0,
			parent_oids: [],
		};
		const doneNote = aThread({
			id: "done-note",
			review_id: "review-1",
			text: "done note",
			commit_oid: commit.oid,
			state: "done",
		});

		mockInvoke.mockImplementation((cmd, args) => {
			const a = args as Record<string, unknown> | undefined;
			switch (cmd) {
				case "get_commit_graph":
					return Promise.resolve({
						commits: [commit],
						max_columns: 1,
						checked: true,
						revision: 1,
					});
				case "list_commit_files":
					return Promise.resolve([]);
				case "get_commit_detail":
					return a?.oid === commit.oid
						? Promise.resolve(detail)
						: Promise.reject("commit not found");
				case "list_reviews":
					return Promise.resolve([
						{
							id: "review-1",
							title: "Review",
							state: "open",
							visible_to_agent: false,
							thread_count: 1,
							unresolved_count: 1,
							pending_count: 0,
							created_at: 0,
						},
					]);
				case "get_active_review":
					return Promise.resolve("review-1");
				case "list_threads":
					return Promise.resolve([doneNote]);
				default:
					return base(cmd, args);
			}
		});

		render(RepoView, {
			props: {
				...baseProps(createMockRemoteState()),
				threadFilter: { states: ["open"], stale: true },
			},
		});

		await fireEvent.click(await screen.findByTestId("commit-row"));
		const note = await screen.findByText("done note");

		expect(note.closest("li")).toHaveStyle({
			display: "none",
		});
	});

	it("leaves automatic fetching to the application scheduler", async () => {
		const scheduler = new FakeScheduler();
		render(RepoView, {
			props: baseProps(createMockRemoteState()),
			context: new Map([[SCHEDULER, scheduler]]),
		});
		await vi.waitFor(() =>
			expect(mockInvoke).toHaveBeenCalledWith(
				"get_commit_graph",
				expect.anything(),
			),
		);
		scheduler.advanceBy(600_000);
		await tick();
		expect(mockInvoke).not.toHaveBeenCalledWith(
			"git_fetch_background",
			expect.anything(),
		);
	});

	it.each(["rebuild", "cached publication"] as const)(
		"reads WIP stats and stashes once during a whole repository %s",
		async (refreshKind) => {
			const scheduler = new FakeScheduler();
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base implementation missing");
			const graphCommand =
				refreshKind === "rebuild" ? "refresh_commit_graph" : "get_commit_graph";
			let initialGraphRead = false;
			let finishRefresh!: (value: unknown) => void;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd === "get_commit_graph" && !initialGraphRead) {
					initialGraphRead = true;
					return Promise.resolve({
						commits: [makeCommit({ oid: "before", summary: "before refresh" })],
						max_columns: 1,
						checked: true,
						revision: 1,
					});
				}
				if (cmd === graphCommand)
					return new Promise((resolve) => {
						finishRefresh = resolve;
					});
				if (cmd === "get_wip_diff_stats")
					return Promise.resolve({
						files_changed: 1,
						insertions: 1,
						deletions: 0,
					});
				return base(cmd, args);
			});
			render(RepoView, {
				props: baseProps(createMockRemoteState()),
				context: new Map([[SCHEDULER, scheduler]]),
			});
			await screen.findByText("before refresh");
			await vi.waitFor(() => {
				expect(mockInvoke).toHaveBeenCalledWith("get_wip_diff_stats", {
					path: "/test/repo",
				});
				expect(mockInvoke).toHaveBeenCalledWith("list_stashes", {
					path: "/test/repo",
				});
			});
			await tick();
			mockInvoke.mockClear();

			fireRepoChanged(
				"/test/repo",
				["readme"],
				refreshKind === "cached publication" ? { graph_revision: 2 } : {},
			);
			await tick();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await vi.waitFor(() => expect(finishRefresh).toBeTypeOf("function"));
			finishRefresh({
				commits: [makeCommit({ oid: "after", summary: "after refresh" })],
				max_columns: 1,
				checked: true,
				revision: 2,
			});
			await screen.findByText("after refresh");
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await tick();

			const calls = (command: string) =>
				mockInvoke.mock.calls.filter(([cmd]) => cmd === command).length;
			expect({
				graph: calls(graphCommand),
				captures: calls("refresh_commit_graph"),
				wip: calls("get_wip_diff_stats"),
				stashes: calls("list_stashes"),
			}).toEqual({
				graph: 1,
				captures: refreshKind === "rebuild" ? 1 : 0,
				wip: 1,
				stashes: 1,
			});
		},
	);

	it.each([true, false])(
		"applies cached ref revisions without ref-triggered worktree scans (active=%s)",
		async (active) => {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base implementation missing");
			let revision = 1;
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "get_commit_graph"
					? Promise.resolve({
							commits: [
								makeCommit({ oid: "oid-1", summary: `revision ${revision}` }),
							],
							max_columns: 1,
							checked: true,
							revision,
						})
					: base(cmd, args),
			);
			const scheduler = new FakeScheduler();
			const props = {
				...baseProps(createMockRemoteState()),
				tabActive: active,
			};
			const view = render(RepoView, {
				props,
				context: new Map([[SCHEDULER, scheduler]]),
			});
			await screen.findByText("revision 1");
			await tick();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await tick();
			mockInvoke.mockClear();
			revision = 3;
			fireRepoChanged("/test/repo", [], { refs_only: true, graph_revision: 2 });
			fireRepoChanged("/test/repo", [], { refs_only: true, graph_revision: 3 });
			await tick();
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			await tick();
			if (!active) {
				for (const command of [
					"get_commit_graph",
					"get_status",
					"get_dirty_counts",
					"get_wip_diff_stats",
					"refresh_commit_graph",
					"list_stashes",
					"get_operation_state",
				]) {
					expect(
						mockInvoke.mock.calls.filter(([cmd]) => cmd === command),
					).toHaveLength(0);
				}
				expect(
					mockInvoke.mock.calls.filter(([cmd]) => cmd === "get_commit_graph"),
				).toHaveLength(0);
				expect(screen.queryByText("revision 1")).toBeTruthy();
				await view.rerender({ ...props, tabActive: true });
				scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
			}
			await screen.findByText("revision 3");
			expect(
				mockInvoke.mock.calls.filter(([cmd]) => cmd === "get_commit_graph"),
			).toHaveLength(1);
			for (const command of [
				"refresh_commit_graph",
				"get_status",
				"get_dirty_counts",
				"get_wip_diff_stats",
				"list_stashes",
				"get_operation_state",
				"diff_unstaged",
			]) {
				expect(
					mockInvoke.mock.calls.filter(([cmd]) => cmd === command),
				).toHaveLength(
					!active &&
						[
							"get_status",
							"get_dirty_counts",
							"get_operation_state",
							"get_wip_diff_stats",
						].includes(command)
						? 1
						: 0,
				);
			}
		},
	);

	// RepoView hosts a single MessageEditor and threads onopenmessageeditor to its
	// merge/revert trigger children. The editor renders nothing until open() is
	// called ({#if isOpen}), so it is exercised end-to-end in the
	// CommitGraph/BranchSidebar suites where the callback is injected; here we only
	// guard that hosting it does not break the mount.
	it("mounts with the MessageEditor host without crashing", () => {
		const { container } = render(RepoView, {
			props: {
				repoPath: "/test/repo",
				remoteState: createMockRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: vi.fn(),
				onleftpanecollapsedchange: vi.fn(),
				onrightpanecollapsedchange: vi.fn(),
				onleftpanewidthchange: vi.fn(),
				onrightpanewidthchange: vi.fn(),
				onleavereview: vi.fn(),
			},
		});
		expect(container.querySelector("main")).toBeTruthy();
		// No message editor dialog is visible before open() is invoked.
		expect(
			container.querySelector('[data-testid="message-editor-backdrop"]'),
		).toBeFalsy();
	});

	describe("diff-in-view commit navigation", () => {
		function makeFileDiff(path: string): FileDiff {
			return {
				path,
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [],
			};
		}

		function makeFileDiffWithContent(path: string, content: string): FileDiff {
			return {
				path,
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [
					{
						header: "@@ -1,1 +1,1 @@",
						old_start: 1,
						old_lines: 1,
						new_start: 1,
						new_lines: 1,
						lines: [
							{
								origin: "Add",
								content,
								old_lineno: null,
								new_lineno: 1,
								spans: [],
							},
						],
					},
				],
			};
		}

		function makeDetail(
			oid: string,
			parentOids: string[] = [],
		): CommitDetailType {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary: `commit ${oid}`,
				body: null,
				message: `commit ${oid}`,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: parentOids,
			};
		}

		let commits: ReturnType<typeof makeCommit>[];
		let filesByOid: Record<string, FileDiff[]>;
		let detailByOid: Record<string, CommitDetailType>;
		// What `diff_commit_file` answers with. Hunkless by default, so a case
		// that cares about the diff's size says so.
		let diffFor: (path: string) => FileDiff;

		beforeEach(() => {
			commits = [];
			filesByOid = {};
			detailByOid = {};
			diffFor = makeFileDiff;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits,
							max_columns: 1,
							revision: 1,
							checked: true,
						});
					case "list_commit_files":
						return Promise.resolve(filesByOid[a?.oid as string] ?? []);
					case "get_commit_detail": {
						const detail = detailByOid[a?.oid as string];
						return detail
							? Promise.resolve(detail)
							: Promise.reject("commit not found");
					}
					case "diff_commit_file":
						return Promise.resolve([diffFor(a?.filePath as string)]);
					default:
						return base(cmd, args);
				}
			});
		});

		async function renderAndGetRows() {
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			const rows = await screen.findAllByTestId("commit-row");
			await drainReplies();
			return rows;
		}

		function diffCommitFileCalls() {
			return mockInvoke.mock.calls.filter((c) => c[0] === "diff_commit_file");
		}

		it("keeps a commit file's diff open when its row is clicked again", async () => {
			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "OPEN DIFF");
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("OPEN DIFF")).toBeTruthy();

			await fireEvent.click(screen.getByRole("option", { name: /f\.ts/ }));
			await drainReplies();

			expect(screen.getByText("OPEN DIFF")).toBeTruthy();
		});

		it("reports opening a commit file diff as a named observation", async () => {
			const observed: {
				name: string;
				attrs?: Record<string, string | number>;
			}[] = [];
			const sink: PerfSink = {
				async write(lines) {
					for (const line of lines) observed.push(JSON.parse(line));
				},
			};
			enablePerf({ sink, frames: false });

			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "added");

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			await flushPerf();
			disablePerf();

			const open = observed.find((s) => s.name === "diff.openCommitFile");
			expect(open?.attrs).toEqual({
				path: "f.ts",
				lines: 1,
				fullFile: "false",
			});
		});

		it("keeps the newest commit-file mode when reloads finish in reverse order", async () => {
			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "INITIAL");
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("INITIAL")).toBeTruthy();

			let resolveFull!: (files: FileDiff[]) => void;
			let resolveHunk!: (files: FileDiff[]) => void;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_commit_file") return base(cmd, args);
				const options = (args as { options: { showFullFile: boolean } })
					.options;
				return new Promise<FileDiff[]>((resolve) => {
					if (options.showFullFile) resolveFull = resolve;
					else resolveHunk = resolve;
				});
			});

			await view.rerender({ ...props, contentMode: "full" });
			await view.rerender({ ...props, contentMode: "hunk" });
			resolveHunk([makeFileDiffWithContent("f.ts", "NEWEST")]);
			expect(await screen.findByText("NEWEST")).toBeTruthy();
			resolveFull([makeFileDiffWithContent("f.ts", "STALE")]);
			await drainReplies();

			expect(screen.queryByText("STALE")).toBeFalsy();
			expect(screen.getByText("NEWEST")).toBeTruthy();
		});

		it("ignores a stale commit-file failure while the newest mode is loading", async () => {
			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "INITIAL");
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("INITIAL")).toBeTruthy();
			let rejectFull!: (reason?: unknown) => void;
			let resolveHunk!: (files: FileDiff[]) => void;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_commit_file") return base(cmd, args);
				const options = (args as { options: { showFullFile: boolean } })
					.options;
				return new Promise<FileDiff[]>((resolve, reject) => {
					if (options.showFullFile) rejectFull = reject;
					else resolveHunk = resolve;
				});
			});

			await view.rerender({ ...props, contentMode: "full" });
			await view.rerender({ ...props, contentMode: "hunk" });
			rejectFull(new Error("stale full-file load failed"));
			await vi.waitFor(() => expect(resolveHunk).toBeTypeOf("function"));

			expect(screen.queryByText("Loading diff…")).toBeFalsy();
			expect(screen.queryByText("Could not load diff")).toBeFalsy();
			resolveHunk([makeFileDiffWithContent("f.ts", "NEWEST")]);
			expect(await screen.findByText("NEWEST")).toBeTruthy();
		});

		it("does not apply a commit-file response after its diff closes", async () => {
			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "INITIAL");
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("INITIAL")).toBeTruthy();
			let resolveDiff!: (files: FileDiff[]) => void;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_commit_file"
					? new Promise<FileDiff[]>((resolve) => {
							resolveDiff = resolve;
						})
					: base(cmd, args),
			);

			await view.rerender({ ...props, contentMode: "full" });
			await fireEvent.click(screen.getByLabelText("Close diff"));
			resolveDiff([makeFileDiffWithContent("f.ts", "CLOSED COMMIT")]);
			await drainReplies();

			expect(screen.queryByText("CLOSED COMMIT")).toBeFalsy();
		});

		it("withholds the previous commit payload when the current mode reload fails", async () => {
			commits = [makeCommit({ oid: "oid-2", summary: "second commit" })];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2") };
			diffFor = (path) => makeFileDiffWithContent(path, "OLD HUNK");
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("OLD HUNK")).toBeTruthy();
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_commit_file"
					? Promise.reject(new Error("full load failed"))
					: base(cmd, args),
			);

			await view.rerender({ ...props, contentMode: "full" });

			expect(await screen.findByText("Could not load diff")).toBeTruthy();
			expect(screen.queryByText("OLD HUNK")).toBeFalsy();
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_commit_file"
					? Promise.resolve([makeFileDiffWithContent("f.ts", "RETRIED FULL")])
					: base(cmd, args),
			);
			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(await screen.findByText("RETRIED FULL")).toBeTruthy();
		});

		it("reopens the viewed file when the pager moves to a commit touching it", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();

			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			expect(diffCommitFileCalls()).toHaveLength(1);
			expect(diffCommitFileCalls()[0][1]).toMatchObject({
				oid: "oid-2",
				filePath: "f.ts",
			});

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(2);
			expect(diffCommitFileCalls()[1][1]).toMatchObject({
				oid: "oid-1",
				filePath: "f.ts",
			});
		});

		it("keeps the shown diff until the next commit's diff lands when the pager steps", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			diffFor = (path) => makeFileDiffWithContent(path, "SECOND DIFF");
			await fireEvent.click(await screen.findByText("f.ts"));
			await screen.findByText("SECOND DIFF");
			let landFirst: ((diffs: FileDiff[]) => void) | undefined;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_commit_file"
					? new Promise((resolve) => {
							landFirst = resolve;
						})
					: base(cmd, args),
			);

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await vi.waitFor(() => expect(landFirst).toBeTypeOf("function"));
			await drainReplies();

			expect(screen.queryByText("Loading diff…")).toBeNull();
			expect(screen.getByText("SECOND DIFF")).toBeTruthy();
			expect(screen.getByText("commit oid-2")).toBeTruthy();
			landFirst?.([makeFileDiffWithContent("f.ts", "FIRST DIFF")]);
			expect(await screen.findByText("FIRST DIFF")).toBeTruthy();
			expect(screen.getByText("commit oid-1")).toBeTruthy();
			expect(screen.queryByText("commit oid-2")).toBeNull();
		});

		describe("when the pager steps while the next diff is read", () => {
			async function openSecondCommitDiff() {
				commits = [
					makeCommit({ oid: "oid-2", summary: "second commit" }),
					makeCommit({ oid: "oid-1", summary: "first commit" }),
				];
				filesByOid = {
					"oid-2": [makeFileDiff("f.ts")],
					"oid-1": [makeFileDiff("f.ts")],
				};
				detailByOid = {
					"oid-2": makeDetail("oid-2", ["oid-1"]),
					"oid-1": makeDetail("oid-1"),
				};
				const rows = await renderAndGetRows();
				await fireEvent.click(rows[0]);
				await drainReplies();
				diffFor = (path) => makeFileDiffWithContent(path, "SECOND DIFF");
				await fireEvent.click(await screen.findByText("f.ts"));
				await screen.findByText("SECOND DIFF");
			}

			it("opens the commit with the read's failure when the diff cannot be read", async () => {
				await openSecondCommitDiff();
				const base = mockInvoke.getMockImplementation();
				if (!base) throw new Error("base invoke implementation missing");
				mockInvoke.mockImplementation((cmd, args) =>
					cmd === "diff_commit_file"
						? Promise.reject(new Error("read failed"))
						: base(cmd, args),
				);

				await fireEvent.click(
					await screen.findByLabelText("Go to older commit"),
				);

				expect(await screen.findByText("Could not load diff")).toBeTruthy();
				expect(screen.getByText("commit oid-1")).toBeTruthy();
				expect(screen.queryByText("SECOND DIFF")).toBeNull();
			});

			it("stays on the shown commit when the diff closes during the read", async () => {
				await openSecondCommitDiff();
				let landFirst: ((diffs: FileDiff[]) => void) | undefined;
				const base = mockInvoke.getMockImplementation();
				if (!base) throw new Error("base invoke implementation missing");
				mockInvoke.mockImplementation((cmd, args) =>
					cmd === "diff_commit_file"
						? new Promise((resolve) => {
								landFirst = resolve;
							})
						: base(cmd, args),
				);
				await fireEvent.click(
					await screen.findByLabelText("Go to older commit"),
				);
				await vi.waitFor(() => expect(landFirst).toBeTypeOf("function"));

				await fireEvent.click(screen.getByLabelText("Close diff"));
				landFirst?.([makeFileDiffWithContent("f.ts", "FIRST DIFF")]);

				await drainReplies();

				expect(screen.getByText("commit oid-2")).toBeTruthy();
				expect(screen.queryByText("commit oid-1")).toBeNull();
				expect(screen.queryByText("FIRST DIFF")).toBeNull();
			});
		});

		it("opens the first file when the new commit does not touch the viewed path", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("g.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();

			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(2);
			expect(diffCommitFileCalls()[1][1]).toMatchObject({
				oid: "oid-1",
				filePath: "g.ts",
			});
		});

		it("shows the empty-commit placeholder instead of the graph when hopping to an empty commit", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			// Defer oid-1's file list so the load gap between the pager click and the
			// list landing is observable: the placeholder must stay hidden through it.
			let resolveFiles: ((files: FileDiff[]) => void) | undefined;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "list_commit_files" && a?.oid === "oid-1") {
					return new Promise((resolve) => {
						resolveFiles = resolve;
					});
				}
				return base(cmd, args);
			});

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();
			expect(screen.queryByText("This commit has no changes")).toBeFalsy();

			resolveFiles?.([]);
			await drainReplies();

			expect(
				await screen.findByText("This commit has no changes"),
			).toBeTruthy();
			expect(graphIsCovered()).toBe(true);
		});

		it("resumes the remembered file after an empty commit", async () => {
			commits = [
				makeCommit({ oid: "oid-3", summary: "third commit" }),
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-3": [makeFileDiff("f.ts")],
				"oid-2": [],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-3": makeDetail("oid-3", ["oid-2"]),
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();
			expect(
				await screen.findByText("This commit has no changes"),
			).toBeTruthy();

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(2);
			expect(diffCommitFileCalls()[1][1]).toMatchObject({
				oid: "oid-1",
				filePath: "f.ts",
			});
		});

		it("returns to the graph rows it left, unread, when the diff closes", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = { "oid-2": [makeFileDiff("f.ts")] };
			detailByOid = { "oid-2": makeDetail("oid-2", ["oid-1"]) };

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			const graphReads = () =>
				mockInvoke.mock.calls.filter((c) => c[0] === "get_commit_graph").length;
			const readsWithDiffOpen = graphReads();
			expect(graphIsCovered()).toBe(true);
			const graph = rows[0].closest(".invisible");
			expect(graph?.contains(document.activeElement)).toBe(false);

			await fireEvent.click(await screen.findByLabelText("Close diff"));
			await drainReplies();

			expect((await screen.findAllByTestId("commit-row"))[0]).toBe(rows[0]);
			expect(graphReads()).toBe(readsWithDiffOpen);
		});

		it("does not auto-open after the diff is closed", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			expect(diffCommitFileCalls()).toHaveLength(1);

			await fireEvent.click(await screen.findByLabelText("Close diff"));
			await drainReplies();

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(1);
		});

		it("ends the mode when the commit detail closes", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			expect(diffCommitFileCalls()).toHaveLength(1);

			await fireEvent.click(
				await screen.findByLabelText("Close commit detail"),
			);
			await drainReplies();

			const newRows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(newRows[1]);
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(1);
		});

		it("does not auto-open when no diff was open", async () => {
			commits = [
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(diffCommitFileCalls()).toHaveLength(0);
		});

		it("applies only the newest commit's files when responses resolve out of order", async () => {
			commits = [
				makeCommit({ oid: "oid-3", summary: "third commit" }),
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-3": [makeFileDiff("f.ts")],
				"oid-2": [makeFileDiff("x.ts")],
				"oid-1": [makeFileDiff("y.ts")],
			};
			detailByOid = {
				"oid-3": makeDetail("oid-3", ["oid-2"]),
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			let resolveFiles: ((files: FileDiff[]) => void) | undefined;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "list_commit_files" && a?.oid === "oid-2") {
					return new Promise((resolve) => {
						resolveFiles = resolve;
					});
				}
				return base(cmd, args);
			});

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();
			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect((await screen.findAllByText("y.ts")).length).toBeGreaterThan(0);

			resolveFiles?.(filesByOid["oid-2"]);
			await drainReplies();

			expect(screen.queryAllByText("x.ts")).toHaveLength(0);
			expect(screen.queryAllByText("y.ts").length).toBeGreaterThan(0);
			expect(
				diffCommitFileCalls().some(
					(c) => (c[1] as Record<string, unknown>).oid === "oid-2",
				),
			).toBe(false);
		});

		it("ignores a stale per-file diff from the previous commit", async () => {
			commits = [
				makeCommit({ oid: "oid-3", summary: "third commit" }),
				makeCommit({ oid: "oid-2", summary: "second commit" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-3": [makeFileDiff("f.ts")],
				"oid-2": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-3": makeDetail("oid-3", ["oid-2"]),
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			let resolveB: ((files: FileDiff[]) => void) | undefined;
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "diff_commit_file" && a?.oid === "oid-2") {
					return new Promise((resolve) => {
						resolveB = resolve;
					});
				}
				if (cmd === "diff_commit_file" && a?.oid === "oid-1") {
					return Promise.resolve([
						makeFileDiffWithContent("f.ts", "C-CONTENT"),
					]);
				}
				return base(cmd, args);
			});

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();
			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(await screen.findByText("C-CONTENT")).toBeTruthy();

			resolveB?.([makeFileDiffWithContent("f.ts", "B-CONTENT")]);
			await drainReplies();

			expect(screen.queryByText("B-CONTENT")).toBeFalsy();
			expect(screen.getByText("C-CONTENT")).toBeTruthy();
		});

		it("stays on the commit and the file it showed when the commit switch fails", async () => {
			commits = [
				makeCommit({ oid: "oid-3", summary: "third commit" }),
				makeCommit({ oid: "oid-2", summary: "second commit (fails)" }),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			filesByOid = {
				"oid-3": [makeFileDiff("f.ts")],
				"oid-1": [makeFileDiff("f.ts")],
			};
			detailByOid = {
				"oid-3": makeDetail("oid-3", ["oid-2"]),
				"oid-2": makeDetail("oid-2", ["oid-1"]),
				"oid-1": makeDetail("oid-1"),
			};
			diffFor = (path) => makeFileDiffWithContent(path, "OPEN DIFF");

			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await screen.findByText("OPEN DIFF");

			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "list_commit_files" && a?.oid === "oid-2") {
					return Promise.reject("boom");
				}
				return base(cmd, args);
			});

			await fireEvent.click(await screen.findByLabelText("Go to older commit"));
			await drainReplies();

			expect(screen.getByText("OPEN DIFF")).toBeVisible();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"commit oid-3",
			);
		});
	});

	describe("interactive rebase from a commit's context menu", () => {
		const HEAD_OID = "aaa1111aaa1111aaa1111aaa1111aaa1111aaa11";
		const CLICKED_OID = "bbb2222bbb2222bbb2222bbb2222bbb2222bbb22";
		const PARENT_OID = "ccc3333ccc3333ccc3333ccc3333ccc3333ccc33";

		function todoItem(oid: string, summary: string) {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary,
				author_name: "Test",
				author_timestamp: 0,
			};
		}

		function makeRebaseDetail(oid: string, summary: string): CommitDetailType {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary,
				body: null,
				message: summary,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: [PARENT_OID],
			};
		}

		function makeRebaseFile(path: string): FileDiff {
			return {
				path,
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [],
			};
		}

		function makeRebaseFileWithContent(
			path: string,
			content: string,
		): FileDiff {
			return {
				...makeRebaseFile(path),
				hunks: [
					{
						header: "@@ -1,1 +1,1 @@",
						old_start: 1,
						old_lines: 1,
						new_start: 1,
						new_lines: 1,
						lines: [
							{
								origin: "Add",
								content,
								old_lineno: null,
								new_lineno: 1,
								spans: [],
							},
						],
					},
				],
			};
		}

		function stubRebaseTodo(
			baseOid: string | null,
			{
				baseBranch = null,
				startKind = "completed",
			}: {
				baseBranch?: string | null;
				startKind?: "completed" | "stopped";
			} = {},
		) {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits: [
								makeCommit({
									oid: HEAD_OID,
									summary: "head commit",
									is_head: true,
									refs: [
										{
											name: "refs/heads/main",
											short_name: "main",
											ref_type: "LocalBranch",
											is_head: true,
											color_index: 0,
										},
									],
								}),
								makeCommit({
									oid: CLICKED_OID,
									summary: "clicked commit",
									in_head_chain: true,
								}),
							],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					case "start_interactive_rebase":
						return Promise.resolve({ kind: startKind });
					case "get_rebase_todo":
						return Promise.resolve({
							source: { ref_name: "refs/heads/main", tip_oid: HEAD_OID },
							base_oid: baseOid,
							base_branch: baseBranch,
							items: [
								todoItem(CLICKED_OID, "clicked commit"),
								todoItem(HEAD_OID, "head commit"),
							],
						});
					default:
						return base(cmd, args);
				}
			});
		}

		beforeEach(_resetToasts);

		async function openTheEditorOnTheClickedCommit(
			props: ComponentProps<typeof RepoView> = baseProps(
				createMockRemoteState(),
			),
			waitForEditor = true,
		) {
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await waitFor(() => {
				expect(menuActions.has("Interactive Rebase...")).toBe(true);
			});
			await getMenuAction("Interactive Rebase...")();
			if (waitForEditor)
				await screen.findByRole("listbox", { name: "Commits to rebase" });
			return view;
		}

		// Under jsdom the inert region carries the property and no attribute a
		// selector could find, so this reads the property.
		function insideInert(el: HTMLElement): boolean {
			for (let node: HTMLElement | null = el; node; node = node.parentElement)
				if ((node as HTMLElement & { inert?: boolean }).inert) return true;

			return false;
		}

		function editorsDetailDivider(): HTMLElement {
			const divider = screen
				.getAllByRole("slider", { name: "Resize detail pane" })
				.find((slider) => !insideInert(slider));
			if (!divider) throw new Error("the editor shows no detail pane divider");
			return divider;
		}

		function rebaseRow(index: number): HTMLElement {
			const row = screen
				.getByRole("listbox", { name: "Commits to rebase" })
				.querySelector<HTMLElement>(`[data-rebase-row="${index}"]`);
			if (!row) throw new Error(`the plan has no row ${index}`);

			return row;
		}

		it("returns to the commit it left selected, unread, when the editor is cancelled", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((command, args) => {
				if (command === "get_commit_detail")
					return Promise.resolve(makeRebaseDetail(HEAD_OID, "head commit"));
				if (command === "list_commit_files") return Promise.resolve([]);
				return base(command, args);
			});
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.contextMenu(rows[1]);
			await waitFor(() => {
				expect(menuActions.has("Interactive Rebase...")).toBe(true);
			});
			await getMenuAction("Interactive Rebase...")();
			await screen.findByRole("listbox", { name: "Commits to rebase" });
			const graphReads = () =>
				mockInvoke.mock.calls.filter(([cmd]) => cmd === "get_commit_graph")
					.length;
			const readsWithEditorOpen = graphReads();

			await fireEvent.click(
				screen.getByRole("button", { name: "Cancel rebase preview" }),
			);
			await drainReplies();

			const [head] = await screen.findAllByTestId("commit-row");
			expect(head).toBe(rows[0]);
			expect(head).toHaveAttribute("aria-selected", "true");
			expect(graphReads()).toBe(readsWithEditorOpen);
		});

		it("leaves the commit selected under the editor where it was when j is pressed", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((command, args) => {
				if (command === "get_commit_detail")
					return Promise.resolve(makeRebaseDetail(HEAD_OID, "head commit"));
				if (command === "list_commit_files") return Promise.resolve([]);
				return base(command, args);
			});
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await drainReplies();
			await fireEvent.contextMenu(rows[1]);
			await waitFor(() => {
				expect(menuActions.has("Interactive Rebase...")).toBe(true);
			});
			await getMenuAction("Interactive Rebase...")();
			await screen.findByRole("listbox", { name: "Commits to rebase" });

			await fireEvent.keyDown(window, { key: "j" });
			await drainReplies();
			await fireEvent.click(
				screen.getByRole("button", { name: "Cancel rebase preview" }),
			);
			await drainReplies();

			const [head] = await screen.findAllByTestId("commit-row");
			expect(head).toHaveAttribute("aria-selected", "true");
		});

		it("leaves the commit selected in a background tab where it was when j is pressed", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((command, args) => {
				if (command === "get_commit_detail")
					return Promise.resolve(makeRebaseDetail(HEAD_OID, "head commit"));
				if (command === "list_commit_files") return Promise.resolve([]);
				return base(command, args);
			});
			const view = render(RepoView, {
				props: baseProps(createMockRemoteState()),
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await screen.findByRole("button", { name: "Go to older commit" });
			await view.rerender({ tabActive: false });

			await fireEvent.keyDown(window, { key: "j" });
			await drainReplies();
			await view.rerender({ tabActive: true });

			const [head] = await screen.findAllByTestId("commit-row");
			expect(head).toHaveAttribute("aria-selected", "true");
		});

		it("closes and reopens the detail pane beside the editor on Enter, keeping the focus on its divider", async () => {
			stubRebaseTodo(PARENT_OID);
			const changes: boolean[] = [];
			let view: Awaited<ReturnType<typeof openTheEditorOnTheClickedCommit>>;
			view = await openTheEditorOnTheClickedCommit({
				...baseProps(createMockRemoteState()),
				onrightpanecollapsedchange: (collapsed) => {
					changes.push(collapsed);
					void view.rerender({ rightPaneCollapsed: collapsed });
				},
			});
			editorsDetailDivider().focus();

			await fireEvent.keyDown(editorsDetailDivider(), { key: "Enter" });
			await fireEvent.keyDown(editorsDetailDivider(), { key: "Enter" });

			expect(changes).toEqual([true, false]);
			expect(editorsDetailDivider()).toHaveFocus();
		});

		it("takes the graph out of focus and pointer reach under the editor", async () => {
			stubRebaseTodo(PARENT_OID);

			await openTheEditorOnTheClickedCommit();

			const [head] = screen.getAllByTestId("commit-row");
			expect(insideInert(head)).toBe(true);
		});

		it("ignores a preview failure that arrives after a newer plan", async () => {
			stubRebaseTodo(PARENT_OID);
			const older = Promise.withResolvers<never>();
			const answer = mockInvoke.getMockImplementation();
			if (!answer) throw new Error("base invoke implementation missing");
			let firstPreview = true;
			mockInvoke.mockImplementation((command, args) => {
				if (command === "get_rebase_todo" && firstPreview) {
					firstPreview = false;
					return older.promise;
				}
				return answer(command, args);
			});
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await waitFor(() =>
				expect(menuActions.has("Interactive Rebase...")).toBe(true),
			);
			const open = getMenuAction("Interactive Rebase...");

			void open();
			await waitFor(() => expect(firstPreview).toBe(false));
			void open();
			await screen.findByRole("listbox", { name: "Commits to rebase" });
			older.reject(
				JSON.stringify({
					code: "fork_point_error",
					message: "Earlier preview failed",
				}),
			);
			await drainReplies();

			expect(
				screen.getByRole("listbox", { name: "Commits to rebase" }),
			).toBeVisible();
			expect(toasts.items).not.toContainEqual(
				expect.objectContaining({ message: "Earlier preview failed" }),
			);
		});

		it.each(["pending", "failed"] as const)(
			"can cancel a %s rebase editor load without starting the rebase",
			async (state) => {
				const loader = holdLazyModule("./RebaseEditor.svelte", "rebase editor");
				stubRebaseTodo(PARENT_OID);

				await openTheEditorOnTheClickedCommit(undefined, false);
				await loader[state]();

				await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
				await drainReplies();

				expect(graphIsShown()).toBe(true);
				loader.expectCancelled();
				expect(
					mockInvoke.mock.calls.some(
						([command]) => command === "start_interactive_rebase",
					),
				).toBe(false);
			},
		);

		it.each(["pending", "failed"] as const)(
			"keeps the rebase plan when a %s commit detail module is cancelled",
			async (state) => {
				const loader = holdLazyModule(
					"./CommitDetail.svelte",
					"commit details",
				);
				stubRebaseTodo(PARENT_OID);
				const base = mockInvoke.getMockImplementation();
				if (!base) throw new Error("base invoke implementation missing");
				mockInvoke.mockImplementation((command, args) => {
					const request = args as Record<string, unknown> | undefined;
					if (
						command === "get_commit_detail" &&
						typeof request?.oid === "string"
					)
						return Promise.resolve(
							makeRebaseDetail(request.oid, "focused commit"),
						);
					return base(command, args);
				});

				await openTheEditorOnTheClickedCommit();
				await loader[state]();

				await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

				expect(
					screen.getByRole("button", { name: "Start Rebase" }),
				).toBeInTheDocument();
				loader.expectCancelled();
			},
		);

		it.each(["pending", "failed"] as const)(
			"returns to the rebase plan when a %s diff module is cancelled",
			async (state) => {
				const loader = holdLazyModule("./DiffPanel.svelte", "diff");
				stubRebaseTodo(PARENT_OID);
				const base = mockInvoke.getMockImplementation();
				if (!base) throw new Error("base invoke implementation missing");
				const file = makeRebaseFile("src/rebase.ts");
				mockInvoke.mockImplementation((command, args) => {
					const request = args as Record<string, unknown> | undefined;
					if (
						command === "get_commit_detail" &&
						typeof request?.oid === "string"
					)
						return Promise.resolve(
							makeRebaseDetail(request.oid, "focused commit"),
						);
					if (command === "list_commit_files") return Promise.resolve([file]);
					if (command === "diff_commit_file") return Promise.resolve([file]);
					return base(command, args);
				});

				await openTheEditorOnTheClickedCommit();
				await fireEvent.click(await screen.findByTitle(file.path));
				await loader[state]();

				await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

				loader.expectCancelled();
				expect(
					screen.getByRole("button", { name: "Start Rebase" }),
				).toBeInTheDocument();
				expect(
					mockInvoke.mock.calls.some(
						([command]) => command === "start_interactive_rebase",
					),
				).toBe(false);
			},
		);

		it("raises a toast when the rebase stops", async () => {
			stubRebaseTodo(PARENT_OID, { startKind: "stopped" });

			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(await screen.findByText("Start Rebase"));
			await drainReplies();

			expect(toasts.items).toContainEqual(
				expect.objectContaining({
					message: "Rebase stopped. Resolve it in the staging panel",
					kind: "error",
				}),
			);
		});

		it("keeps the edited plan open when git refuses to start the rebase", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "start_interactive_rebase"
					? Promise.reject(
							JSON.stringify({
								code: "rebase_error",
								message: "cannot rebase: You have unstaged changes.",
							}),
						)
					: base(cmd, args),
			);
			await openTheEditorOnTheClickedCommit();
			const firstRow = document.querySelector("[data-rebase-row]") as Element;
			await fireEvent.click(firstRow);
			await fireEvent.keyDown(firstRow, { key: "d" });

			await fireEvent.click(
				screen.getByRole("button", { name: "Start Rebase" }),
			);
			await drainReplies();

			expect(
				screen
					.getAllByRole("button", { name: /^Action for / })
					.map((action) => action.textContent?.trim()),
			).toEqual(["Drop", "Pick"]);
			expect(
				screen.getByRole("button", { name: "Start Rebase" }),
			).toBeEnabled();
			expect(
				screen.getByRole("button", { name: "Cancel rebase preview" }),
			).toBeEnabled();
		});

		it("starts the rebase once when Start is pressed again while it runs", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "start_interactive_rebase"
					? new Promise(() => {})
					: base(cmd, args),
			);
			await openTheEditorOnTheClickedCommit();
			const start = screen.getByRole("button", { name: "Start Rebase" });

			await fireEvent.click(start);
			await fireEvent.click(start);
			await drainReplies();

			expect(
				mockInvoke.mock.calls.filter(
					([command]) => command === "start_interactive_rebase",
				),
			).toHaveLength(1);
		});

		it("labels a root-based rebase as onto root", async () => {
			stubRebaseTodo(null);

			await openTheEditorOnTheClickedCommit();

			expect(await screen.findByText("root")).toBeTruthy();
		});

		it("names the base by the branch that points at it", async () => {
			stubRebaseTodo(PARENT_OID, { baseBranch: "release" });

			await openTheEditorOnTheClickedCommit();

			expect(
				await within(
					screen.getByRole("region", { name: "Interactive rebase" }),
				).findByRole("button", { name: "release" }),
			).toBeTruthy();
		});

		it("names a base no branch points at by its short SHA", async () => {
			stubRebaseTodo(PARENT_OID);

			await openTheEditorOnTheClickedCommit();

			expect(
				await screen.findByRole("button", { name: PARENT_OID.slice(0, 7) }),
			).toBeTruthy();
		});

		it("starts the rebase at the base the backend resolved, not the clicked commit", async () => {
			stubRebaseTodo(PARENT_OID);

			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(await screen.findByText("Start Rebase"));
			await drainReplies();

			expect(mockInvoke).toHaveBeenCalledWith("start_interactive_rebase", {
				path: "/test/repo",
				source: { ref_name: "refs/heads/main", tip_oid: HEAD_OID },
				baseOid: PARENT_OID,
				todoItems: [
					{
						oid: CLICKED_OID,
						action: "pick",
						summary: "clicked commit",
						newMessage: null,
					},
					{
						oid: HEAD_OID,
						action: "pick",
						summary: "head commit",
						newMessage: null,
					},
				],
			});
		});

		it("keeps the newest rebase diff options when older reloads finish last", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const path = "src/rebase.ts";
			let diffCall = 0;
			let resolveOld: ((files: FileDiff[]) => void) | undefined;
			let resolveNew: ((files: FileDiff[]) => void) | undefined;
			let rejectOld: ((reason?: unknown) => void) | undefined;
			let resolveNewest: ((files: FileDiff[]) => void) | undefined;
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string") {
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				}
				if (cmd === "list_commit_files" && typeof a?.oid === "string") {
					return Promise.resolve([makeRebaseFile(path)]);
				}
				if (cmd === "diff_commit_file") {
					diffCall++;
					if (diffCall === 1) {
						return Promise.resolve([
							makeRebaseFileWithContent(path, "INITIAL"),
						]);
					}
					if (diffCall === 2) {
						return new Promise<FileDiff[]>((resolve) => {
							resolveOld = resolve;
						});
					}
					if (diffCall === 3) {
						return new Promise<FileDiff[]>((resolve) => {
							resolveNew = resolve;
						});
					}
					if (diffCall === 4) {
						return new Promise<FileDiff[]>((_resolve, reject) => {
							rejectOld = reject;
						});
					}
					return new Promise<FileDiff[]>((resolve) => {
						resolveNewest = resolve;
					});
				}
				return base(cmd, args);
			});

			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle(path));
			expect(await screen.findByText("INITIAL")).toBeTruthy();
			await fireEvent.click(screen.getByTitle("Ignore whitespace changes"));
			await fireEvent.click(screen.getByTitle("Show full file"));
			if (!resolveOld || !resolveNew) {
				throw new Error("the first rebase diff reload pair did not enter");
			}
			resolveNew([makeRebaseFileWithContent(path, "NEWEST")]);
			expect(await screen.findByText("NEWEST")).toBeTruthy();
			resolveOld([makeRebaseFileWithContent(path, "STALE")]);
			await drainReplies();
			expect(screen.queryByText("STALE")).toBeFalsy();

			await fireEvent.click(screen.getByTitle("Ignore whitespace changes"));
			await fireEvent.click(screen.getByTitle("Show hunks"));
			if (!rejectOld || !resolveNewest) {
				throw new Error("the second rebase diff reload pair did not enter");
			}
			resolveNewest([makeRebaseFileWithContent(path, "LATEST")]);
			expect(await screen.findByText("LATEST")).toBeTruthy();
			rejectOld(new Error("stale diff failed"));
			await drainReplies();
			expect(toasts.items).not.toContainEqual(
				expect.objectContaining({
					message: "stale diff failed",
					kind: "error",
				}),
			);
		});

		it("reloads the diff left open under the editor when the diff options change", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string")
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				if (cmd === "list_commit_files")
					return Promise.resolve([
						makeRebaseFile(
							a?.oid === HEAD_OID ? "src/main.ts" : "src/rebase.ts",
						),
					]);
				if (cmd === "diff_commit_file")
					return Promise.resolve([
						makeRebaseFileWithContent(String(a?.filePath), "A DIFF"),
					]);
				return base(cmd, args);
			});
			const diffPreferences = DiffPreferences.defaults();
			const props = { ...baseProps(createMockRemoteState()), diffPreferences };
			render(RepoView, { props });
			const [head] = await screen.findAllByTestId("commit-row");
			await fireEvent.click(head);
			await fireEvent.click(
				await within(await screen.findByTestId("commit-detail")).findByTitle(
					"src/main.ts",
				),
			);
			await screen.findByText("A DIFF");
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await waitFor(() => {
				expect(menuActions.has("Interactive Rebase...")).toBe(true);
			});
			await getMenuAction("Interactive Rebase...")();
			await screen.findByRole("listbox", { name: "Commits to rebase" });
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle("src/rebase.ts"));
			await waitFor(() =>
				expect(screen.getAllByText("A DIFF")).toHaveLength(2),
			);

			diffPreferences.changeIgnoreWhitespace(true);

			await waitFor(() => {
				const reloaded = mockInvoke.mock.calls
					.filter(
						([cmd, args]) =>
							cmd === "diff_commit_file" &&
							(args as { options: { ignoreWhitespace: boolean } }).options
								.ignoreWhitespace,
					)
					.map(([, args]) => (args as { filePath: string }).filePath);
				expect(reloaded.sort()).toEqual(["src/main.ts", "src/rebase.ts"]);
			});
		});

		it("withholds the rebase payload when the current mode reload fails", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const path = "src/rebase.ts";
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string") {
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				}
				if (cmd === "list_commit_files" && typeof a?.oid === "string") {
					return Promise.resolve([makeRebaseFile(path)]);
				}
				if (cmd === "diff_commit_file") {
					return Promise.resolve([
						makeRebaseFileWithContent(path, "OLD REBASE"),
					]);
				}
				return base(cmd, args);
			});
			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle(path));
			expect(await screen.findByText("OLD REBASE")).toBeTruthy();
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_commit_file"
					? Promise.reject(new Error("rebase full failed"))
					: base(cmd, args),
			);

			await fireEvent.click(screen.getByTitle("Show full file"));

			expect(await screen.findByText("Could not load diff")).toBeTruthy();
			expect(screen.queryByText("OLD REBASE")).toBeFalsy();
		});

		it("hides a retained rebase hunk payload while that file's full content loads", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const first = "src/first.ts";
			const second = "src/second.ts";
			const firstFullRequested = Promise.withResolvers<void>();
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string") {
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				}
				if (cmd === "list_commit_files" && typeof a?.oid === "string") {
					return Promise.resolve([
						makeRebaseFile(first),
						makeRebaseFile(second),
					]);
				}
				if (cmd === "diff_commit_file") {
					const request = args as {
						filePath: string;
						options: DiffRequestOptions;
					};
					const path = request.filePath;
					const full = request.options.showFullFile;
					if (path === first && full) {
						firstFullRequested.resolve();
						return new Promise<FileDiff[]>(() => {});
					}
					return Promise.resolve([
						makeRebaseFileWithContent(
							path,
							`${path} ${full ? "FULL" : "HUNK"}`,
						),
					]);
				}
				return base(cmd, args);
			});
			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle(first));
			expect(await screen.findByText(`${first} HUNK`)).toBeTruthy();
			await fireEvent.click(screen.getByTitle(second));
			expect(await screen.findByText(`${second} HUNK`)).toBeTruthy();
			await fireEvent.click(screen.getByTitle("Show full file"));
			expect(await screen.findByText(`${second} FULL`)).toBeTruthy();

			await fireEvent.click(screen.getByTitle(first));
			await firstFullRequested.promise;

			expect(screen.queryByText(`${first} HUNK`)).toBeFalsy();
			expect(screen.getByText("Loading diff…")).toBeTruthy();
		});

		it("keeps a rebase file on screen while it reloads in the same mode", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const path = "src/rebase.ts";
			const filteredRequested = Promise.withResolvers<void>();
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string") {
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				}
				if (cmd === "list_commit_files" && typeof a?.oid === "string") {
					return Promise.resolve([makeRebaseFile(path)]);
				}
				if (cmd === "diff_commit_file") {
					const request = args as { options: DiffRequestOptions };
					if (request.options.ignoreWhitespace) {
						filteredRequested.resolve();
						return new Promise<FileDiff[]>(() => {});
					}
					return Promise.resolve([
						makeRebaseFileWithContent(path, "ORIGINAL REBASE"),
					]);
				}
				return base(cmd, args);
			});
			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle(path));
			expect(await screen.findByText("ORIGINAL REBASE")).toBeTruthy();

			await fireEvent.click(screen.getByTitle("Ignore whitespace changes"));
			await filteredRequested.promise;

			expect(screen.getByText("ORIGINAL REBASE")).toBeVisible();
		});

		it("does not apply a rebase diff response after its file closes", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const path = "src/rebase.ts";
			let resolveDiff!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && typeof a?.oid === "string") {
					return Promise.resolve(makeRebaseDetail(a.oid, "focused commit"));
				}
				if (cmd === "list_commit_files" && typeof a?.oid === "string") {
					return Promise.resolve([makeRebaseFile(path)]);
				}
				if (cmd === "diff_commit_file") {
					return new Promise<FileDiff[]>((resolve) => {
						resolveDiff = resolve;
					});
				}
				return base(cmd, args);
			});

			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await fireEvent.click(await screen.findByTitle(path));
			await vi.waitFor(() => expect(resolveDiff).toBeTypeOf("function"));
			await screen.findByText("Loading diff…");
			await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));
			resolveDiff([makeRebaseFileWithContent(path, "CLOSED REBASE")]);
			await drainReplies();

			expect(screen.queryByText("CLOSED REBASE")).toBeFalsy();
			expect(screen.queryByText("Loading diff…")).toBeFalsy();
		});

		it("matches review comments in the focused rebase diff", async () => {
			stubRebaseTodo(PARENT_OID);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const fileDiff: FileDiff = {
				path: "src/rebase.ts",
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [
					{
						header: "@@ -1,1 +1,1 @@",
						old_start: 1,
						old_lines: 1,
						new_start: 1,
						new_lines: 1,
						lines: [
							{
								origin: "Add",
								content: "const rebase = true;",
								old_lineno: null,
								new_lineno: 1,
								spans: [],
							},
						],
					},
				],
			};
			const detail: CommitDetailType = {
				oid: CLICKED_OID,
				short_oid: CLICKED_OID.slice(0, 7),
				summary: "clicked commit",
				body: null,
				message: "clicked commit",
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: [PARENT_OID],
			};
			const thread = aThread({
				id: "rebase-thread",
				review_id: "review-1",
				text: "rebase comment",
				anchor: {
					commit_oid: CLICKED_OID,
					file_path: fileDiff.path,
					source: "Diff",
					side: "New",
					start_line: 1,
					end_line: 1,
				},
			});
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				if (cmd === "get_commit_detail" && a?.oid === CLICKED_OID) {
					return Promise.resolve(detail);
				}
				if (cmd === "list_commit_files" && a?.oid === CLICKED_OID) {
					return Promise.resolve([fileDiff]);
				}
				if (cmd === "diff_commit_file" && a?.oid === CLICKED_OID) {
					return Promise.resolve([fileDiff]);
				}
				if (cmd === "list_reviews") {
					return Promise.resolve([
						{
							id: "review-1",
							title: "Review",
							state: "open",
							visible_to_agent: false,
							thread_count: 1,
							unresolved_count: 1,
							pending_count: 0,
							created_at: 0,
						},
					]);
				}
				if (cmd === "get_active_review") return Promise.resolve("review-1");
				if (cmd === "list_threads") return Promise.resolve([thread]);
				return base(cmd, args);
			});

			await openTheEditorOnTheClickedCommit();
			await fireEvent.click(rebaseRow(1));
			await screen.findByTitle("src/rebase.ts");
			await fireEvent.click(screen.getByTitle("src/rebase.ts"));

			expect(
				(await screen.findAllByText("rebase comment")).length,
			).toBeGreaterThan(0);
		});
	});

	describe("compare selection (TRUNK-1)", () => {
		function makeFileDiff(path: string): FileDiff {
			return {
				path,
				old_path: null,
				status: "Modified",
				is_binary: false,
				old_size: null,
				new_size: null,
				old_id: null,
				new_id: null,
				hunks: [],
			};
		}

		function makeFileDiffWithContent(path: string, content: string): FileDiff {
			const diff = makeFileDiff(path);
			diff.hunks = [
				{
					header: "@@ -1,0 +1,1 @@",
					old_start: 1,
					old_lines: 0,
					new_start: 1,
					new_lines: 1,
					lines: [
						{
							origin: "Add",
							content,
							old_lineno: null,
							new_lineno: 1,
							spans: [],
						},
					],
				},
			];
			return diff;
		}

		function makeDetail(
			oid: string,
			parentOids: string[] = [],
		): CommitDetailType {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary: `commit ${oid}`,
				body: null,
				message: `commit ${oid}`,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: parentOids,
			};
		}

		let commits: ReturnType<typeof makeCommit>[];

		beforeEach(() => {
			// oid-3 → oid-2 → oid-1, newest first, mirroring the graph order.
			commits = [
				makeCommit({
					oid: "oid-3",
					summary: "third commit",
					parent_oids: ["oid-2"],
				}),
				makeCommit({
					oid: "oid-2",
					summary: "second commit",
					parent_oids: ["oid-1"],
				}),
				makeCommit({ oid: "oid-1", summary: "first commit" }),
			];
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				const a = args as Record<string, unknown> | undefined;
				switch (cmd) {
					case "get_commit_graph":
						return Promise.resolve({
							commits,
							max_columns: 1,
							revision: 1,
							checked: true,
						});
					case "list_commit_files":
						return Promise.resolve([]);
					case "get_commit_detail":
						return Promise.resolve(
							makeDetail(
								a?.oid as string,
								commits.find((c) => c.oid === a?.oid)?.parent_oids ?? [],
							),
						);
					case "list_compare_files":
						return Promise.resolve([makeFileDiff("f.ts")]);
					case "compare_stat":
						return Promise.resolve({
							insertions: 5,
							deletions: 2,
							files_changed: 1,
						});
					case "diff_compare_file":
						return Promise.resolve([makeFileDiff(a?.filePath as string)]);
					default:
						return base(cmd, args);
				}
			});
		});

		async function renderAndGetRows() {
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			const rows = await screen.findAllByTestId("commit-row");
			await drainReplies();
			return rows;
		}

		function compareCalls() {
			return mockInvoke.mock.calls.filter((c) => c[0] === "list_compare_files");
		}

		it("returns to staging when a commit is closed while what draws its details is still being read", async () => {
			const view = holdLazyModule("./CommitDetail.svelte", "commit details");
			const scheduler = new FakeScheduler();
			render(RepoView, {
				props: baseProps(createMockRemoteState()),
				context: new Map([[SCHEDULER, scheduler]]),
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await view.requested;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);

			await fireEvent.click(
				await screen.findByLabelText("Close commit detail"),
			);

			expect(
				await screen.findByRole("button", { name: "Commit" }),
			).toBeInTheDocument();
		});

		it("selects no commit and says its details could not be loaded when what draws them cannot be read", async () => {
			_resetToasts();
			const view = holdLazyModule("./CommitDetail.svelte", "commit details");
			render(RepoView, {
				props: baseProps(createMockRemoteState()),
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[0]);
			await view.requested;

			view.fails();

			await vi.waitFor(() =>
				expect(toasts.items.map(({ message }) => message)).toEqual([
					"Could not load commit details",
				]),
			);
			expect(rows[0]).toHaveAttribute("aria-selected", "false");
		});

		it.each(["pending", "failed"] as const)(
			"returns to commit details when a %s comparison module is cancelled",
			async (state) => {
				const loader = holdLazyModule("./ComparePanel.svelte", "comparison");
				render(RepoView, {
					props: baseProps(createMockRemoteState()),
				});

				const rows = await screen.findAllByTestId("commit-row");
				await fireEvent.click(rows[2]);
				await screen.findByLabelText("Close commit detail");
				await fireEvent.click(rows[0], { metaKey: true });
				await loader[state]();

				await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

				expect(
					await screen.findByLabelText("Close commit detail"),
				).toBeInTheDocument();
				loader.expectCancelled();
			},
		);

		it("cmd-clicking a second commit opens the compare, first pick as Base", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]); // oid-1
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true }); // oid-3
			await drainReplies();

			expect(compareCalls()).toHaveLength(1);
			expect(compareCalls()[0][1]).toMatchObject({
				baseOid: "oid-1",
				targetOid: "oid-3",
			});
			const header = await screen.findByTestId("compare-header");
			expect(header.textContent).toContain("oid-1");
			expect(header.textContent).toContain("oid-3");
		});

		it("shift-clicking compares parent(oldest) to newest", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[0]); // oid-3
			await drainReplies();
			await fireEvent.click(rows[1], { shiftKey: true }); // oid-2, older
			await drainReplies();

			expect(compareCalls()).toHaveLength(1);
			expect(compareCalls()[0][1]).toMatchObject({
				baseOid: "oid-1",
				targetOid: "oid-3",
			});
		});

		it("swap flips Base and Target and reloads", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();

			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);
			await drainReplies();

			expect(compareCalls()).toHaveLength(2);
			expect(compareCalls()[1][1]).toMatchObject({
				baseOid: "oid-3",
				targetOid: "oid-1",
			});
		});

		it("clicking a compare file opens its Base-to-Target diff", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();

			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			const calls = mockInvoke.mock.calls.filter(
				(c) => c[0] === "diff_compare_file",
			);
			expect(calls).toHaveLength(1);
			expect(calls[0][1]).toMatchObject({
				baseOid: "oid-1",
				targetOid: "oid-3",
				filePath: "f.ts",
			});
		});

		it("keeps a compare file's diff open when its row is clicked again", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await screen.findByRole("button", { name: "Close diff" });

			await fireEvent.click(screen.getByRole("option", { name: /f\.ts/ }));
			await drainReplies();

			expect(screen.getByRole("button", { name: "Close diff" })).toBeTruthy();
		});

		it("reads a compare file once when its row is clicked again", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await screen.findByRole("button", { name: "Close diff" });

			await fireEvent.click(screen.getByRole("option", { name: /f\.ts/ }));
			await drainReplies();

			const reads = mockInvoke.mock.calls.filter(
				(c) => c[0] === "diff_compare_file",
			);
			expect(reads).toHaveLength(1);
		});

		it("keeps the newest compare mode when reloads finish in reverse order", async () => {
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			await fireEvent.click(await screen.findByText("f.ts"));
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let resolveFull!: (files: FileDiff[]) => void;
			let resolveHunk!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				const options = (args as { options: { showFullFile: boolean } })
					.options;
				return new Promise<FileDiff[]>((resolve) => {
					if (options.showFullFile) resolveFull = resolve;
					else resolveHunk = resolve;
				});
			});

			await view.rerender({ ...props, contentMode: "full" });
			await view.rerender({ ...props, contentMode: "hunk" });
			resolveHunk([makeFileDiffWithContent("f.ts", "NEW COMPARE")]);
			expect(await screen.findByText("NEW COMPARE")).toBeTruthy();
			resolveFull([makeFileDiffWithContent("f.ts", "STALE COMPARE")]);
			await drainReplies();

			expect(screen.queryByText("STALE COMPARE")).toBeFalsy();
			expect(screen.getByText("NEW COMPARE")).toBeTruthy();
		});

		it("ignores a stale compare failure while the newest mode is loading", async () => {
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			await fireEvent.click(await screen.findByText("f.ts"));
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let rejectFull!: (reason?: unknown) => void;
			let resolveHunk!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				const options = (args as { options: { showFullFile: boolean } })
					.options;
				return new Promise<FileDiff[]>((resolve, reject) => {
					if (options.showFullFile) rejectFull = reject;
					else resolveHunk = resolve;
				});
			});

			await view.rerender({ ...props, contentMode: "full" });
			await view.rerender({ ...props, contentMode: "hunk" });
			rejectFull(new Error("stale compare load failed"));
			await vi.waitFor(() => expect(resolveHunk).toBeTypeOf("function"));

			expect(screen.queryByText("Could not load diff")).toBeFalsy();
			resolveHunk([makeFileDiffWithContent("f.ts", "NEW COMPARE")]);
			expect(await screen.findByText("NEW COMPARE")).toBeTruthy();
		});

		it("withholds the compare payload when the current mode reload fails", async () => {
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_compare_file"
					? Promise.resolve([makeFileDiffWithContent("f.ts", "OLD COMPARE")])
					: base(cmd, args),
			);
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("OLD COMPARE")).toBeTruthy();
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_compare_file"
					? Promise.reject(new Error("compare full failed"))
					: base(cmd, args),
			);

			await view.rerender({ ...props, contentMode: "full" });

			expect(await screen.findByText("Could not load diff")).toBeTruthy();
			expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
			expect(screen.queryByText("OLD COMPARE")).toBeFalsy();
		});

		it("does not apply a compare response after its file closes", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let resolveDiff!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_compare_file"
					? new Promise<FileDiff[]>((resolve) => {
							resolveDiff = resolve;
						})
					: base(cmd, args),
			);
			await fireEvent.click(await screen.findByText("f.ts"));
			await fireEvent.click(await screen.findByLabelText("Close diff"));

			resolveDiff([makeFileDiffWithContent("f.ts", "CLOSED COMPARE")]);
			await drainReplies();

			expect(screen.queryByText("CLOSED COMPARE")).toBeFalsy();
		});

		it("does not apply a compare response after switching files", async () => {
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "list_compare_files"
					? Promise.resolve([makeFileDiff("f.ts"), makeFileDiff("g.ts")])
					: base(cmd, args),
			);
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			let resolveF!: (files: FileDiff[]) => void;
			let resolveG!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				const path = (args as { filePath: string }).filePath;
				return new Promise<FileDiff[]>((resolve) => {
					if (path === "f.ts") resolveF = resolve;
					else resolveG = resolve;
				});
			});

			await fireEvent.click(await screen.findByText("f.ts"));
			await fireEvent.click(await screen.findByText("g.ts"));
			await screen.findByText("Loading diff…");
			resolveF([makeFileDiffWithContent("f.ts", "OLD FILE")]);
			await drainReplies();
			expect(screen.queryByText("OLD FILE")).toBeFalsy();
			resolveG([makeFileDiffWithContent("g.ts", "NEW FILE")]);

			expect(await screen.findByText("NEW FILE")).toBeTruthy();
		});

		it("does not apply a compare response after the pair swaps", async () => {
			const props = {
				...baseProps(createMockRemoteState()),
				contentMode: "hunk" as const,
				oncontentmodechange: vi.fn(),
			};
			const view = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			await fireEvent.click(await screen.findByText("f.ts"));
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let resolveDiff!: (files: FileDiff[]) => void;
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "diff_compare_file"
					? new Promise<FileDiff[]>((resolve) => {
							resolveDiff = resolve;
						})
					: base(cmd, args),
			);

			await view.rerender({ ...props, contentMode: "full" });
			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);
			resolveDiff([makeFileDiffWithContent("f.ts", "OLD PAIR")]);
			await drainReplies();

			expect(screen.queryByText("OLD PAIR")).toBeFalsy();
			expect(await screen.findByTestId("compare-header")).toHaveTextContent(
				"oid-3",
			);
		});

		it("keeps the open file open when the pair swaps", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				const pair = args as { baseOid: string; targetOid: string };
				return Promise.resolve([
					makeFileDiffWithContent(
						"f.ts",
						`${pair.baseOid} TO ${pair.targetOid}`,
					),
				]);
			});
			await fireEvent.click(await screen.findByText("f.ts"));
			const opened =
				(await screen.findByText(/ TO /)).textContent?.trimEnd() ?? "";
			const [from, to] = opened.split(" TO ");

			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);

			expect(await screen.findByText(`${to} TO ${from}`)).toBeTruthy();
		});

		it("keeps the open diff on screen until the swapped diff loads", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const swappedDiff = Promise.withResolvers<FileDiff[]>();
			let diffs = 0;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				diffs += 1;
				if (diffs === 2) return swappedDiff.promise;
				return Promise.resolve([makeFileDiffWithContent("f.ts", "FIRST WAY")]);
			});
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("FIRST WAY")).toBeTruthy();

			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);
			await vi.waitFor(() => expect(diffs).toBe(2));
			await drainReplies();

			expect(screen.getByText("FIRST WAY")).toBeTruthy();
			expect(screen.queryByText("Loading diff…")).toBeNull();
			swappedDiff.resolve([makeFileDiffWithContent("f.ts", "OTHER WAY")]);
			expect(await screen.findByText("OTHER WAY")).toBeTruthy();
		});

		it("swaps back for a second click before the first swap lands", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			const swap = await screen.findByLabelText("Swap comparison direction");

			await fireEvent.click(swap);
			await fireEvent.click(swap);
			await drainReplies();

			expect(compareCalls().at(-1)?.[1]).toMatchObject({
				baseOid: "oid-1",
				targetOid: "oid-3",
			});
		});

		it("says why the swapped diff did not load", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			await fireEvent.click(rows[0], { metaKey: true });
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let diffs = 0;
			mockInvoke.mockImplementation((cmd, args) => {
				if (cmd !== "diff_compare_file") return base(cmd, args);
				diffs += 1;
				if (diffs === 2) return Promise.reject(new Error("swap diff failed"));
				return Promise.resolve([makeFileDiffWithContent("f.ts", "FIRST WAY")]);
			});
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("FIRST WAY")).toBeTruthy();

			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);

			expect(await screen.findByText("Could not load diff")).toBeTruthy();
			expect(screen.queryByText("FIRST WAY")).toBeNull();
		});

		it("reopens a renamed file under its name in the swapped direction", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const forward = { baseOid: "" };
			mockInvoke.mockImplementation((cmd, args) => {
				const pair = args as { baseOid: string; filePath: string };
				if (cmd === "list_compare_files") {
					forward.baseOid ||= pair.baseOid;
					const renamed =
						pair.baseOid === forward.baseOid
							? { path: "new.ts", old_path: "old.ts" }
							: { path: "old.ts", old_path: "new.ts" };
					return Promise.resolve([
						{ ...makeFileDiff(renamed.path), ...renamed, status: "Renamed" },
					]);
				}
				if (cmd === "diff_compare_file")
					return Promise.resolve([
						makeFileDiffWithContent(pair.filePath, `DIFF OF ${pair.filePath}`),
					]);
				return base(cmd, args);
			});
			await fireEvent.click(rows[0], { metaKey: true });
			await fireEvent.click(await screen.findByText("new.ts"));
			expect(await screen.findByText("DIFF OF new.ts")).toBeTruthy();

			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);

			expect(await screen.findByText("DIFF OF old.ts")).toBeTruthy();
		});

		it("keeps a file picked while the swap loads", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			let release!: () => void;
			let lists = 0;
			mockInvoke.mockImplementation((cmd, args) => {
				const pair = args as { filePath: string };
				if (cmd === "list_compare_files") {
					lists += 1;
					const files = [makeFileDiff("f.ts"), makeFileDiff("g.ts")];
					if (lists === 1) return Promise.resolve(files);
					return new Promise<FileDiff[]>((resolve) => {
						release = () => resolve(files);
					});
				}
				if (cmd === "diff_compare_file")
					return Promise.resolve([
						makeFileDiffWithContent(pair.filePath, `DIFF OF ${pair.filePath}`),
					]);
				return base(cmd, args);
			});
			await fireEvent.click(rows[0], { metaKey: true });
			await fireEvent.click(await screen.findByText("f.ts"));
			expect(await screen.findByText("DIFF OF f.ts")).toBeTruthy();
			await fireEvent.click(
				await screen.findByLabelText("Swap comparison direction"),
			);
			await vi.waitFor(() => expect(lists).toBe(2));

			await fireEvent.click(await screen.findByText("g.ts"));
			release();

			expect(await screen.findByText("DIFF OF g.ts")).toBeTruthy();
			await drainReplies();
			expect(screen.queryByText("DIFF OF f.ts")).toBeFalsy();
		});

		it("closes a file picked while a new pair loads when that pair lacks it", async () => {
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					contentMode: "hunk" as const,
					oncontentmodechange: vi.fn(),
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.click(rows[2]);
			const base = mockInvoke.getMockImplementation();
			if (!base) throw new Error("base invoke implementation missing");
			const newPairFiles = Promise.withResolvers<FileDiff[]>();
			let lists = 0;
			mockInvoke.mockImplementation((cmd, args) => {
				const pair = args as { filePath: string };
				if (cmd === "list_compare_files") {
					lists += 1;
					if (lists === 1)
						return Promise.resolve([
							makeFileDiff("f.ts"),
							makeFileDiff("g.ts"),
						]);
					return newPairFiles.promise;
				}
				if (cmd === "diff_compare_file") {
					if (lists > 1 && pair.filePath === "g.ts") return Promise.resolve([]);
					return Promise.resolve([
						makeFileDiffWithContent(pair.filePath, `DIFF OF ${pair.filePath}`),
					]);
				}
				return base(cmd, args);
			});
			await fireEvent.click(rows[0], { metaKey: true });
			await screen.findByText("g.ts");
			await fireEvent.click(rows[1], { metaKey: true });
			await vi.waitFor(() => expect(lists).toBe(2));

			await fireEvent.click(screen.getByText("g.ts"));
			await screen.findByRole("button", { name: "Close diff" });

			newPairFiles.resolve([makeFileDiff("f.ts")]);

			await waitFor(() =>
				expect(screen.queryByRole("button", { name: "Close diff" })).toBeNull(),
			);
			expect(screen.queryByText("g.ts")).toBeNull();
		});

		it("escape clears the compare", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			expect(await screen.findByTestId("compare-header")).toBeTruthy();

			await fireEvent.keyDown(window, { key: "Escape" });
			await drainReplies();

			expect(screen.queryByTestId("compare-header")).toBeNull();
		});

		it("a plain click on a third commit dissolves the compare", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]); // oid-1
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true }); // oid-3
			await drainReplies();
			expect(await screen.findByTestId("compare-header")).toBeTruthy();

			await fireEvent.click(rows[1]); // oid-2, no modifier
			await drainReplies();

			expect(screen.queryByTestId("compare-header")).toBeNull();
		});

		it("clicking the WIP row dissolves the compare", async () => {
			const withCompare = mockInvoke.getMockImplementation();
			if (!withCompare)
				throw new Error("compare invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "get_dirty_counts"
					? Promise.resolve({ staged: 1, unstaged: 0, conflicted: 0 })
					: withCompare(cmd, args),
			);
			render(RepoView, { props: baseProps(createMockRemoteState()) });
			// The WIP row and the three commit rows resolve from independent fetches
			// (get_dirty_counts vs. get_commit_graph); wait for all four rather than
			// the first row findAllByTestId happens to see.
			const rows = await vi.waitFor(() => {
				const found = screen.getAllByTestId("commit-row");
				if (found.length < 4) throw new Error("not all rows painted yet");
				return found;
			});
			await drainReplies();
			// rows[0] is the WIP row; commits shift down one.
			await fireEvent.click(rows[3]); // oid-1
			await drainReplies();
			await fireEvent.click(rows[1], { metaKey: true }); // oid-3
			await drainReplies();
			expect(await screen.findByTestId("compare-header")).toBeTruthy();

			await fireEvent.click(rows[0]);
			await drainReplies();

			expect(screen.queryByTestId("compare-header")).toBeNull();
		});

		it("a review jump to a commit dissolves the compare", async () => {
			const withCompare = mockInvoke.getMockImplementation();
			if (!withCompare)
				throw new Error("compare invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "list_session_commits"
					? Promise.resolve([
							aSessionCommit({
								oid: "oid-2",
								short_oid: "oid-2",
								summary: "second commit",
							}),
						])
					: withCompare(cmd, args),
			);
			const props = baseProps(createMockRemoteState());
			const { rerender } = render(RepoView, { props });
			const rows = await screen.findAllByTestId("commit-row");
			await drainReplies();
			await fireEvent.click(rows[2]); // oid-1
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true }); // oid-3
			await drainReplies();
			expect(await screen.findByTestId("compare-header")).toBeTruthy();

			await rerender({ ...props, reviewActive: true });
			await drainReplies();
			await fireEvent.click(
				await screen.findByLabelText("Jump to commit oid-2"),
			);
			await drainReplies();

			expect(screen.queryByTestId("compare-header")).toBeNull();
		});

		it("a compare diff offers no comment affordance", async () => {
			const rows = await renderAndGetRows();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();

			await screen.findByLabelText("Close diff");
			expect(screen.queryByRole("button", { name: "Comment File" })).toBeNull();
		});

		it("escape in an inactive tab leaves the compare diff alone", async () => {
			render(RepoView, {
				props: { ...baseProps(createMockRemoteState()), tabActive: false },
			});
			const rows = await screen.findAllByTestId("commit-row");
			await drainReplies();
			await fireEvent.click(rows[2]);
			await drainReplies();
			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();
			await fireEvent.click(await screen.findByText("f.ts"));
			await drainReplies();
			// The file diff covers the graph in the center pane.
			expect(graphIsCovered()).toBe(true);

			await fireEvent.keyDown(window, { key: "Escape" });
			await drainReplies();

			expect(graphIsCovered()).toBe(true);
			expect(await screen.findByTestId("compare-header")).toBeTruthy();
		});

		it("the comment badge empties while a compare is open", async () => {
			const withCompare = mockInvoke.getMockImplementation();
			if (!withCompare)
				throw new Error("compare invoke implementation missing");
			mockInvoke.mockImplementation((cmd, args) =>
				cmd === "get_active_review"
					? Promise.resolve("r1")
					: cmd === "list_threads"
						? Promise.resolve([
								aThread({
									id: "t1",
									review_id: "r1",
									text: "a note",
									commit_oid: "oid-1",
								}),
							])
						: withCompare(cmd, args),
			);
			const counts = vi.fn();
			render(RepoView, {
				props: {
					...baseProps(createMockRemoteState()),
					oncommentcountschange: counts,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await drainReplies();
			await fireEvent.click(rows[2]); // oid-1 — its commit-level note counts
			await screen.findByTestId("commit-detail");
			expect(counts.mock.calls.at(-1)?.[0].view).toBe(1);

			await fireEvent.click(rows[0], { metaKey: true });
			await drainReplies();

			expect(counts.mock.calls.at(-1)?.[0].view).toBe(0);
		});
	});
});
