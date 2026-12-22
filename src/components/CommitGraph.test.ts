import { CheckMenuItem, MenuItem } from "@tauri-apps/api/menu";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ask } from "@tauri-apps/plugin-dialog";
import {
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import {
	afterEach,
	assert,
	beforeEach,
	describe,
	expect,
	it,
	vi,
} from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { makeCommit, makeRef } from "../__tests__/helpers/factories";
import { reportWidthOf } from "../__tests__/helpers/fake-resize-observer.js";
import { createFakeReviewComments } from "../__tests__/helpers/fake-review-comments.svelte.js";
import { restoreLayout, stubLayout } from "../__tests__/helpers/layout-stub.js";
import { drawPageIn } from "../__tests__/helpers/page-fonts.js";
import { noReviewCounts } from "../__tests__/helpers/review-props.js";
import {
	INSTALLED_FAMILY,
	stubTextWidth,
} from "../__tests__/helpers/text-canvas.js";
import { aThread } from "../__tests__/helpers/thread-fixture.js";
import { CHECKOUT_CONFLICT_MESSAGE } from "../lib/checkout.js";
import { MESSAGE_FLOOR } from "../lib/column-widths.js";
import type { CommandName } from "../lib/command-name.js";
import {
	COLUMN_PADDING_X,
	LANE_WIDTH,
	TABLE_INSET_X,
} from "../lib/graph-constants.js";
import { safeInvoke } from "../lib/invoke.js";
import { createRemoteState } from "../lib/remote-state.svelte.js";
import { SCHEDULER } from "../lib/scheduler.js";
import { THUMB_CLASS, trackScrollActivity } from "../lib/scrollbar-activity.js";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import type {
	GraphCommit,
	RebasePreviewTarget,
	ReviewTally,
} from "../lib/types.js";
import CommitGraph from "./CommitGraph.svelte";

// jsdom lays out no text, so a range's width is the stubbed font's measure of
// what it holds. The Message pan measures each summary this way.
if (typeof Range.prototype.getBoundingClientRect === "undefined") {
	Range.prototype.getBoundingClientRect = function (this: Range) {
		return { width: stubTextWidth(this.toString()) } as DOMRect;
	};
}

// Stub Element.scrollTo for jsdom — VirtualList uses viewport.scrollTo()
if (typeof Element.prototype.scrollTo === "undefined") {
	Element.prototype.scrollTo = () => {};
}
if (typeof Element.prototype.scrollIntoView === "undefined") {
	Element.prototype.scrollIntoView = () => {};
}

// Mock safeInvoke at the wrapper layer so tests can dispatch by command name and
// reject with TrunkError shapes for the error branching tests.
vi.mock("../lib/invoke.js", async () => {
	const actual =
		await vi.importActual<typeof import("../lib/invoke.js")>(
			"../lib/invoke.js",
		);
	return {
		...actual,
		safeInvoke: vi.fn(),
	};
});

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

vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/api/window", () => ({
	getCurrentWindow: vi.fn().mockReturnValue({
		onResized: vi.fn().mockResolvedValue(() => {}),
		onMoved: vi.fn().mockResolvedValue(() => {}),
		isMaximized: vi.fn().mockResolvedValue(false),
		isFullscreen: vi.fn().mockResolvedValue(false),
	}),
}));

// Capture every menu item's { text -> action } so tests can invoke the exact
// callback the user triggers when picking a context-menu entry. This is the only
// way the merge/revert handlers (wired through Tauri context menus) are reachable
// in jsdom; firing the captured action IS the observable user behavior.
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
const menusShown = vi.hoisted((): true[] => []);
vi.mock("@tauri-apps/api/menu", () => ({
	Menu: {
		new: vi.fn().mockResolvedValue({
			popup: async () => {
				menusShown.push(true);
			},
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
	Submenu: {
		new: vi.fn((opts: { text: string }) => {
			void opts;
			return Promise.resolve({});
		}),
	},
}));

vi.mock("@tauri-apps/plugin-window-state", () => ({}));

const TEST_COMMITS = [
	makeCommit({
		oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
		summary: "first commit",
		is_head: true,
	}),
	makeCommit({
		oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
		summary: "second commit",
		parent_oids: ["aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa"],
	}),
];

// Install the dispatcher. Reads route by command name; tests override individual
// commands via `extra` (called BEFORE this installer to layer rejections).
type DispatchOverride = (
	cmd: CommandName,
	args?: Record<string, unknown>,
) => unknown | undefined;
function installReads(
	opts: { commits?: typeof TEST_COMMITS; override?: DispatchOverride } = {},
) {
	const commits = opts.commits ?? TEST_COMMITS;
	vi.mocked(safeInvoke).mockReset();
	vi.mocked(safeInvoke).mockImplementation((cmd, args) => {
		const overridden = opts.override?.(cmd, args);
		if (overridden !== undefined) return overridden as Promise<unknown>;
		switch (cmd) {
			case "get_commit_graph":
				return Promise.resolve({
					commits,
					max_columns: 1,
					revision: 1,
					checked: true,
				});
			case "refresh_commit_graph":
				return Promise.resolve({
					commits,
					max_columns: 1,
					revision: 2,
					checked: true,
				});
			case "list_stashes":
			case "list_remotes":
				return Promise.resolve([]);
			case "get_commit_stats":
				return Promise.resolve({});
			default:
				return Promise.resolve(undefined);
		}
	});
}

async function flush() {
	await new Promise((r) => setTimeout(r, 0));
	await tick();
}

// jsdom inherits custom properties but never substitutes var(), so a cell's
// width is resolved here the way the engine would resolve it.
function renderedWidth(cell: HTMLElement): string {
	const width = getComputedStyle(cell).width;
	const reference = /^var\((--[\w-]+)\)$/.exec(width);
	if (!reference) return width;
	return getComputedStyle(cell).getPropertyValue(reference[1]).trim();
}

// Reports the commit list at a width the test sets, and nothing else, so the
// virtual list keeps the observer it gets everywhere else.
function observeListAt(width: number) {
	const list = reportWidthOf(
		(target) => target.getAttribute("role") === "listbox",
		width,
	);

	return {
		resize: async (next: number) => {
			list.resize(next);
			await flush();
		},
	};
}

function toasted(): { message: string; kind: string }[] {
	return toasts.items.map(({ message, kind }) => ({ message, kind }));
}

function errorsShown(): string[] {
	return toasted()
		.filter(({ kind }) => kind === "error")
		.map(({ message }) => message);
}

beforeEach(() => {
	vi.clearAllMocks();
	vi.mocked(ask).mockResolvedValue(false);
	_resetToasts();
	menuActions.clear();
	menusShown.length = 0;
	installReads();
});

afterEach(() => {
	vi.unstubAllGlobals();
});

describe("CommitGraph", () => {
	it("does not fall back to raw counts when a filtered map is explicitly empty", async () => {
		const reviewComments = createFakeReviewComments();
		reviewComments.seed({
			threads: [
				aThread({
					id: "open-thread",
					state: "open",
					commit_oid: TEST_COMMITS[0].oid,
				}),
				aThread({
					id: "done-thread",
					state: "done",
					commit_oid: TEST_COMMITS[0].oid,
				}),
			],
			activeReviewId: "REVIEW01",
		});
		await reviewComments.refresh();

		const { container } = render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
				reviewComments,
				commentCounts: new Map(),
			},
		});
		await waitFor(() => {
			expect(screen.getByText("first commit")).toBeInTheDocument();
		});

		expect(container.querySelectorAll(".comment-badge")).toHaveLength(0);
	});

	it("forwards independent filtered counts and tones to commit and WIP rows", async () => {
		const { container } = render(CommitGraph, {
			props: {
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
				wipCount: 1,
				commentCounts: new Map([
					[TEST_COMMITS[0].oid, 2],
					["__wip__", 1],
				]),
				commentTallies: new Map<string, ReviewTally>([
					[TEST_COMMITS[0].oid, { addressed: 2 }],
					["__wip__", { stale: 1 }],
				]),
			},
		});
		await screen.findByText("first commit");

		const badges = container.querySelectorAll(".comment-badge-pill");
		expect(badges).toHaveLength(2);
		expect(badges[0]).toHaveTextContent("1");
		expect(badges[0]).toHaveClass("tone-stale");
		expect(badges[1]).toHaveTextContent("2");
		expect(badges[1]).toHaveClass("tone-addressed");
	});

	it("renders without crashing", () => {
		const { container } = render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});
		expect(container).toBeTruthy();
	});

	// The graph defaults to a single lane, which is narrower than the word
	// "Graph" — that header shows its icon instead, covered by the header tests
	// further down.
	it("renders column headers", async () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});
		await waitFor(() => {
			expect(screen.getByText("Branch/Tag")).toBeInTheDocument();
		});
		expect(screen.getByText("Message")).toBeInTheDocument();
		expect(screen.getByText("Author")).toBeInTheDocument();
		expect(screen.getByText("Date")).toBeInTheDocument();
		expect(screen.getByText("SHA")).toBeInTheDocument();
	});

	it("sizes the header row from the shared panel-header height", async () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});

		const headerBar = (await screen.findByText("Date")).closest(
			"[data-testid=column-header]",
		)?.parentElement;

		expect(headerBar).toHaveClass("h-bar");
	});

	it("renders commit summaries after data loads", async () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});
		expect(await screen.findByText("first commit")).toBeInTheDocument();
		expect(await screen.findByText("second commit")).toBeInTheDocument();
	});

	it("is a listbox that takes more than one selected commit", () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});

		expect(screen.getByRole("listbox")).toHaveAttribute(
			"aria-multiselectable",
			"true",
		);
	});

	it("is a keyed list, which lifts its selected commits in the neutral key fill while it holds the focus", () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});

		expect(screen.getByRole("listbox")).toHaveClass("keyed-list");
	});

	describe("arrow keys", () => {
		it("selects the first commit on ArrowDown", async () => {
			const oncommitselect = vi.fn();
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					oncommitselect,
				},
			});
			await screen.findByText("first commit");

			await fireEvent.keyDown(screen.getByRole("listbox"), {
				key: "ArrowDown",
			});

			expect(oncommitselect).toHaveBeenCalledTimes(1);
		});

		// With no commit selected the staging panel shows the uncommitted changes,
		// so their row is where the arrow keys start from.
		it("moves from the uncommitted changes to the first commit on ArrowDown", async () => {
			const oncommitselect = vi.fn();
			const onWipClick = vi.fn();
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					wipCount: 1,
					oncommitselect,
					onWipClick,
				},
			});
			await screen.findByText("first commit");

			await fireEvent.keyDown(screen.getByRole("listbox"), {
				key: "ArrowDown",
			});

			expect(oncommitselect).toHaveBeenCalledWith(TEST_COMMITS[0].oid);
			expect(onWipClick).not.toHaveBeenCalled();
		});

		it.each([
			{ name: "Cmd+ArrowDown", key: "ArrowDown", metaKey: true },
			{ name: "Shift+ArrowDown", key: "ArrowDown", shiftKey: true },
			{ name: "Alt+ArrowDown", key: "ArrowDown", altKey: true },
		])("leaves the selection alone on $name", async ({ name: _, ...init }) => {
			const oncommitselect = vi.fn();
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					oncommitselect,
				},
			});
			await screen.findByText("first commit");

			await fireEvent.keyDown(screen.getByRole("listbox"), init);

			expect(oncommitselect).not.toHaveBeenCalled();
		});

		it("hands focus back to the list when search closes", async () => {
			const { component } = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await screen.findByText("first commit");
			component.openFind();
			const input = await screen.findByRole("textbox");
			input.focus();

			await fireEvent.keyDown(input, { key: "Escape" });

			expect(screen.getByRole("listbox")).toHaveFocus();
		});

		it("keeps focus on the list when a row is clicked", async () => {
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const [row] = await screen.findAllByRole("option");

			row.focus();

			expect(screen.getByRole("listbox")).toHaveFocus();
		});
	});

	it("calls list_stashes on mount", async () => {
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});
		await waitFor(() => {
			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("list_stashes", {
				path: "/test/repo",
			});
		});
	});

	describe("merge/revert routing through MessageEditor (76-03)", () => {
		// A non-head commit carrying a local branch ref, plus a head commit on
		// its own branch — the precondition for the "Merge X into Y" menu item
		// (CommitGraph.svelte: clickedBranch && headBranchName).
		const FEATURE_COMMIT = makeCommit({
			oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
			summary: "feature work",
			refs: [makeRef({ short_name: "feature", ref_type: "LocalBranch" })],
		});
		const HEAD_COMMIT = makeCommit({
			oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
			summary: "main tip",
			is_head: true,
			refs: [
				makeRef({ short_name: "main", ref_type: "LocalBranch", is_head: true }),
			],
		});
		const MERGE_FIXTURE = [HEAD_COMMIT, FEATURE_COMMIT];

		async function openContextMenu(rowIndex: number) {
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[rowIndex]);
			await flush();
		}

		function menuItemOptions(text: string): { enabled?: boolean } {
			const call = vi
				.mocked(MenuItem.new)
				.mock.calls.find((c) => (c[0] as { text: string }).text === text);
			if (!call) throw new Error(`no menu item created for "${text}"`);
			return call[0] as { enabled?: boolean };
		}

		async function openTheMenuOnACommit(inHeadChain: boolean) {
			installReads({
				commits: [
					HEAD_COMMIT,
					makeCommit({
						oid: "ddd444ddd444ddd4ddd444ddd444ddd4ddd444dd",
						summary: "older commit",
						in_head_chain: inHeadChain,
					}),
				],
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(1);
		}

		it("offers an interactive rebase on a commit in HEAD's history", async () => {
			await openTheMenuOnACommit(true);

			expect(menuItemOptions("Interactive Rebase...").enabled).toBe(true);
		});

		it("refuses an interactive rebase on a commit outside HEAD's history", async () => {
			await openTheMenuOnACommit(false);

			expect(menuItemOptions("Interactive Rebase...").enabled).toBe(false);
		});

		async function openTheMenuOnRow(commits: GraphCommit[], row: number) {
			installReads({ commits });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(row);
		}

		it("offers a fast-forward to a commit that descends from HEAD", async () => {
			const child = makeCommit({
				oid: "eee555eee555eee5eee555eee555eee5eee555ee",
				parent_oids: [HEAD_COMMIT.oid],
			});
			await openTheMenuOnRow([child, HEAD_COMMIT], 0);

			expect(menuItemOptions("Fast-forward main to here").enabled).toBe(true);
		});

		it("refuses a fast-forward to a commit HEAD cannot reach forward", async () => {
			await openTheMenuOnRow(MERGE_FIXTURE, 1);

			expect(menuItemOptions("Fast-forward main to here").enabled).toBe(false);
		});

		it("reports no error for a cherry-pick stopped on conflicts", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "cherry_pick"
						? Promise.reject({
								code: "conflict_state",
								message: "hint: after resolving the conflicts, mark them",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(1);

			await getMenuAction("Cherry-pick")();
			await flush();

			expect(errorsShown()).toEqual([]);
		});

		it("reports a cherry-pick that fails for another reason", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "cherry_pick"
						? Promise.reject({
								code: "cherry_pick_error",
								message: "bad object",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(1);

			await getMenuAction("Cherry-pick")();
			await flush();

			expect(errorsShown()).toEqual(["bad object"]);
		});

		it("says why nothing was picked when HEAD already has the commit's changes", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "cherry_pick"
						? Promise.reject({
								code: "cherry_pick_empty",
								message: "The previous cherry-pick is now empty",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(1);

			await getMenuAction("Cherry-pick")();
			await flush();

			const picked = MERGE_FIXTURE[1];
			expect(toasted()).toEqual([
				{
					message: `HEAD already has the changes in ${picked.short_oid} "${picked.summary}", so there was nothing to cherry-pick.`,
					kind: "success",
				},
			]);
		});

		it("revert: begin -> editor -> revert_continue with edited message", async () => {
			const onopenmessageeditor = vi.fn().mockResolvedValue("edited revert");
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "revert_commit_begin"
						? Promise.resolve({ message: "Revert default" })
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor,
				},
			});
			await openContextMenu(0);
			await getMenuAction("Revert")();
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith(
				"revert_commit_begin",
				{
					path: "/test/repo",
					oid: HEAD_COMMIT.oid,
				},
			);
			expect(onopenmessageeditor).toHaveBeenCalledWith(
				"Revert default",
				"Revert commit message",
			);
			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("revert_continue", {
				path: "/test/repo",
				message: "edited revert",
			});
		});

		it("says why nothing was reverted when HEAD already undoes the commit", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "revert_commit_begin"
						? Promise.reject({
								code: "revert_empty",
								message:
									"HEAD already undoes this commit's changes, so there was nothing to revert.",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(1);

			await getMenuAction("Revert")();
			await flush();

			const reverted = MERGE_FIXTURE[1];
			expect(toasted()).toEqual([
				{
					message: `HEAD already undoes the changes in ${reverted.short_oid} "${reverted.summary}", so there was nothing to revert.`,
					kind: "success",
				},
			]);
		});

		it("says the revert ended without a commit when nothing was left to commit", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) => {
					if (cmd === "revert_commit_begin")
						return Promise.resolve({ message: "Revert default" });
					if (cmd === "revert_continue") return Promise.resolve("skipped");
					return undefined;
				},
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor: vi.fn().mockResolvedValue("edited revert"),
				},
			});
			await openContextMenu(0);

			await getMenuAction("Revert")();
			await flush();

			expect(toasted()).toEqual([
				{
					message:
						"Nothing was left to commit, so the revert ended without a commit.",
					kind: "success",
				},
			]);
		});

		it("reports no error for a revert stopped on conflicts", async () => {
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "revert_commit_begin"
						? Promise.reject({
								code: "conflict_state",
								message: "error: could not revert aaa111a... main tip",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await openContextMenu(0);

			await getMenuAction("Revert")();
			await flush();

			expect(errorsShown()).toEqual([]);
		});

		it("revert: cancel (null) does not invoke revert_continue", async () => {
			const onopenmessageeditor = vi.fn().mockResolvedValue(null);
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "revert_commit_begin"
						? Promise.resolve({ message: "Revert default" })
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor,
				},
			});
			await openContextMenu(0);
			await getMenuAction("Revert")();
			await flush();

			expect(onopenmessageeditor).toHaveBeenCalled();
			expect(vi.mocked(safeInvoke)).not.toHaveBeenCalledWith(
				"revert_continue",
				expect.anything(),
			);
		});

		it("merge ready: begin -> editor -> merge_continue with edited message", async () => {
			const onopenmessageeditor = vi.fn().mockResolvedValue("edited merge");
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "merge_branch_begin"
						? Promise.resolve({ kind: "ready", message: "Merge default" })
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor,
				},
			});
			await openContextMenu(1);
			await getMenuAction("Merge feature into main")();
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("merge_branch_begin", {
				path: "/test/repo",
				branch: "refs/heads/feature",
			});
			expect(onopenmessageeditor).toHaveBeenCalledWith(
				"Merge default",
				"Merge commit message",
			);
			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("merge_continue", {
				path: "/test/repo",
				message: "edited merge",
			});
		});

		it("merge fast_forwarded: no editor, no merge_continue", async () => {
			const onopenmessageeditor = vi.fn();
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "merge_branch_begin"
						? Promise.resolve({ kind: "fast_forwarded" })
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor,
				},
			});
			await openContextMenu(1);
			await getMenuAction("Merge feature into main")();
			await flush();

			expect(onopenmessageeditor).not.toHaveBeenCalled();
			expect(vi.mocked(safeInvoke)).not.toHaveBeenCalledWith(
				"merge_continue",
				expect.anything(),
			);
		});

		it("merge conflicts: no editor opened", async () => {
			const onopenmessageeditor = vi.fn();
			installReads({
				commits: MERGE_FIXTURE,
				override: (cmd) =>
					cmd === "merge_branch_begin"
						? Promise.resolve({ kind: "conflicts" })
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenmessageeditor,
				},
			});
			await openContextMenu(1);
			await getMenuAction("Merge feature into main")();
			await flush();

			expect(onopenmessageeditor).not.toHaveBeenCalled();
			expect(vi.mocked(safeInvoke)).not.toHaveBeenCalledWith(
				"merge_continue",
				expect.anything(),
			);
		});
	});

	// App.svelte keeps every tab mounted in one document, so a document-rooted
	// query returns the first match in DOM order rather than this instance's.
	describe("with a second graph mounted", () => {
		const scrollTargets: Element[] = [];
		const originalScrollTo = Element.prototype.scrollTo;

		beforeEach(() => {
			scrollTargets.length = 0;
			Element.prototype.scrollTo = function scrollTo() {
				scrollTargets.push(this);
			};
		});

		afterEach(() => {
			Element.prototype.scrollTo = originalScrollTo;
		});

		// Only one tab is ever active, so the background graph is the realistic
		// shape for both the focus target and the toggle guard.
		function renderPair() {
			const first = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/repo/a",
					remoteState: createRemoteState(),
					tabActive: false,
				},
			});
			const second = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/repo/b",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			return { first, second };
		}

		it("focuses its own search input", async () => {
			const { first, second } = renderPair();
			await flush();

			second.component.openFind();
			await flush();
			const field = second.getByPlaceholderText("Search commits…");
			assert(field instanceof HTMLInputElement);
			await fireEvent.input(field, { target: { value: "change" } });
			field.blur();

			second.component.openFind();
			await flush();

			expect(field).toHaveFocus();
			expect(field.selectionStart).toBe(0);
			expect(field.selectionEnd).toBe(field.value.length);
			expect(first.container.contains(document.activeElement)).toBe(false);
		});

		it("leaves a background tab's search closed", async () => {
			const { first } = renderPair();
			await flush();

			first.component.openFind();
			await flush();

			expect(first.queryByPlaceholderText("Search commits…")).toBeNull();
		});

		it("centers the row in its own viewport", async () => {
			const { second } = renderPair();
			await flush();
			scrollTargets.length = 0;

			await second.component.scrollToOid(TEST_COMMITS[1].oid);
			await flush();

			expect(second.container.contains(scrollTargets.at(-1) ?? null)).toBe(
				true,
			);
		});
	});

	// CommitRow drops the graph cell when the column is hidden, so the flex-1
	// message cell slides into the band the overlay still painted into.
	describe("hidden graph column", () => {
		function withGraphColumn(graph: boolean) {
			installReads({
				override: (cmd, args) =>
					cmd === "prefs_get" && args?.key === "column_visibility"
						? Promise.resolve({
								ref: true,
								graph,
								message: true,
								diff: true,
								author: true,
								date: true,
								sha: true,
							})
						: undefined,
			});

			return render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
		}

		const count = (container: HTMLElement, selector: string) =>
			container.querySelectorAll(selector).length;

		it("draws the dots when the column is shown", async () => {
			const { container } = withGraphColumn(true);

			await waitFor(() => {
				expect(count(container, ".overlay-dots circle")).toBe(2);
			});
		});

		it("draws no dots or rails when the column is hidden", async () => {
			const { container } = withGraphColumn(false);

			await waitFor(() => {
				expect(screen.getAllByText("first commit").length).toBe(1);
			});
			await flush();

			expect(count(container, ".overlay-dots")).toBe(0);
			expect(count(container, ".overlay-paths")).toBe(0);
		});
	});

	function listViewport(container: HTMLElement): HTMLElement {
		return container.querySelector(".virtual-list-viewport") as HTMLElement;
	}

	// jsdom lays nothing out, so the list reports no sideways range unless
	// told to.
	function scrollTableSideways(container: HTMLElement) {
		const viewport = listViewport(container);
		Object.defineProperty(viewport, "scrollWidth", { value: 900 });
		Object.defineProperty(viewport, "clientWidth", { value: 700 });
	}

	// jsdom lays nothing out, so the list's left edge is 0 and a pointer's x is
	// its distance from there.
	function wheelAt(
		container: HTMLElement,
		x: number,
		deltas: { deltaX: number; deltaY?: number },
	): WheelEvent {
		const event = new WheelEvent("wheel", {
			bubbles: true,
			cancelable: true,
			clientX: TABLE_INSET_X + x,
			...deltas,
		});
		listViewport(container).dispatchEvent(event);
		return event;
	}

	function sidewaysThumb(): HTMLElement | null {
		return document.querySelector(`.${THUMB_CLASS}[data-axis=horizontal]`);
	}

	function dragThumbPastItsEnd() {
		sidewaysThumb()?.dispatchEvent(
			new MouseEvent("pointerdown", { bubbles: true, clientX: 0 }),
		);
		window.dispatchEvent(
			new MouseEvent("pointermove", { bubbles: true, clientX: 1000 }),
		);
		window.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }));
	}

	// A sideways gesture over the Graph column pans its lanes. Branch/Tag is
	// hidden unless a test gives it a width, so the Graph column starts at the
	// list's left edge.
	describe("a sideways wheel", () => {
		const graphWidth = LANE_WIDTH + 2 * COLUMN_PADDING_X;

		// A column the user narrowed, to one lane unless told otherwise, holding
		// `lanes` of them. Branch/Tag shows only when given a width of its own.
		function mountGraph(
			lanes: number,
			widths: { graph?: number; ref?: number } = {},
		) {
			const sized = {
				graph: widths.graph ?? graphWidth,
				...(widths.ref === undefined ? {} : { ref: widths.ref }),
			};
			installReads({
				override: (cmd, args) => {
					if (cmd === "get_commit_graph" || cmd === "refresh_commit_graph")
						return Promise.resolve({
							commits: TEST_COMMITS,
							max_columns: lanes,
							checked: true,
							revision: 1,
						});
					if (cmd !== "prefs_get") return undefined;
					if (args?.key === "column_user_widths:/test/repo")
						return Promise.resolve(sized);
					if (args?.key === "column_visibility")
						return Promise.resolve({
							ref: widths.ref !== undefined,
							graph: true,
							message: true,
							diff: true,
							author: true,
							date: true,
							sha: true,
						});
					return undefined;
				},
			});

			return render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
		}

		function lanesOffset(container: HTMLElement): number {
			const transform =
				container.querySelector(".overlay-paths")?.getAttribute("transform") ??
				"";
			const offset = /translate\((-?[\d.]+),/.exec(transform)?.[1];
			if (offset === undefined) {
				throw new Error(`no lanes offset in "${transform}"`);
			}
			return Number(offset);
		}

		it("pans the lanes when it lands on the Graph column", async () => {
			const { container } = mountGraph(4);
			await flush();
			const before = lanesOffset(container);

			wheelAt(container, 5, { deltaX: 10 });
			await tick();

			expect(lanesOffset(container)).toBe(before - 10);
		});

		it("leaves the lanes still under a swipe past the Graph column", async () => {
			const { container } = mountGraph(4);
			await flush();
			const before = lanesOffset(container);

			wheelAt(container, graphWidth + 20, { deltaX: 10 });
			await tick();

			expect(lanesOffset(container)).toBe(before);
		});

		it("leaves the gesture to the table when the lanes fit their column", async () => {
			const { container } = mountGraph(1);
			await flush();
			scrollTableSideways(container);

			const event = wheelAt(container, 5, { deltaX: 10 });

			expect(event.defaultPrevented).toBe(false);
		});

		it("leaves a gesture with no sideways part to the list", async () => {
			const { container } = mountGraph(4);
			await flush();
			scrollTableSideways(container);

			const event = wheelAt(container, 5, { deltaX: 0, deltaY: 30 });

			expect(event.defaultPrevented).toBe(false);
		});

		// A trackpad drifts sideways as it scrolls down, and WebKit hands the page
		// the drift whole; its own scrollers hold the swipe to its main axis.
		it.each([
			{ direction: "down", deltaY: 30 },
			{ direction: "up", deltaY: -30 },
		])(
			"leaves the lanes still under a swipe $direction more vertical than sideways",
			async ({ deltaY }) => {
				const { container } = mountGraph(4);
				await flush();
				const before = lanesOffset(container);

				wheelAt(container, 5, { deltaX: 10, deltaY });
				await tick();

				expect(lanesOffset(container)).toBe(before);
			},
		);

		it("leaves the lanes still under a swipe as vertical as it is sideways", async () => {
			const { container } = mountGraph(4);
			await flush();
			const before = lanesOffset(container);

			wheelAt(container, 5, { deltaX: 20, deltaY: 20 });
			await tick();

			expect(lanesOffset(container)).toBe(before);
		});

		// Scrolled a column past the Graph column, the point 5px in from the
		// list's edge is past it.
		it("finds the Graph column where the scrolled table has carried it", async () => {
			const { container } = mountGraph(4);
			await flush();
			listViewport(container).scrollLeft = graphWidth + 16;
			const before = lanesOffset(container);

			wheelAt(container, 5, { deltaX: 10 });
			await tick();

			expect(lanesOffset(container)).toBe(before);
		});

		describe("when the table scrolls sideways", () => {
			it("keeps the table still while it pans the lanes", async () => {
				const { container } = mountGraph(4);
				await flush();
				scrollTableSideways(container);

				const event = wheelAt(container, 5, { deltaX: 10 });

				expect(event.defaultPrevented).toBe(true);
			});

			it("leaves a swipe more vertical than sideways to the engine", async () => {
				const { container } = mountGraph(4);
				await flush();
				scrollTableSideways(container);

				const event = wheelAt(container, 5, { deltaX: 10, deltaY: 30 });

				expect(event.defaultPrevented).toBe(false);
			});

			it("keeps the list still under a swipe more sideways than vertical", async () => {
				const { container } = mountGraph(4);
				await flush();
				scrollTableSideways(container);

				wheelAt(container, 5, { deltaX: 30, deltaY: 10 });

				expect(listViewport(container).scrollTop).toBe(0);
			});

			// As a page takes over the scroll once a section inside it reaches its
			// end (João, 2026-09-23).
			it("hands the gesture on to the table once the lanes reach their end", async () => {
				const { container } = mountGraph(4);
				await flush();
				scrollTableSideways(container);
				wheelAt(container, 5, { deltaX: 1000 });
				await tick();
				const end = lanesOffset(container);

				const event = wheelAt(container, 5, { deltaX: 10 });
				await tick();

				expect({
					prevented: event.defaultPrevented,
					lanes: lanesOffset(container),
				}).toEqual({ prevented: false, lanes: end });
			});

			it("hands a gesture back toward the start on to the table while the lanes are at their start", async () => {
				const { container } = mountGraph(4);
				await flush();
				scrollTableSideways(container);

				const event = wheelAt(container, 5, { deltaX: -10 });

				expect(event.defaultPrevented).toBe(false);
			});
		});

		// A 568px list lays its rows out in 560px, and a third of that, 186px, is
		// the most a fit gives forty lanes, so the refitted column still pans.
		it("returns the lanes to their start when the Graph divider is double-clicked", async () => {
			observeListAt(568);
			const { container } = mountGraph(40, { graph: 100 });
			await flush();
			const start = lanesOffset(container);
			wheelAt(container, 5, { deltaX: 50 });
			await tick();

			await fireEvent.dblClick(
				container.querySelector(
					"[data-testid=column-header] > [data-column=graph] [role=slider]",
				) as Element,
			);
			await flush();

			expect(lanesOffset(container)).toBe(start);
		});

		describe("with the scrollbar tracker running", () => {
			let stopTracking: () => void;

			beforeEach(() => {
				stopTracking = trackScrollActivity();
			});

			afterEach(() => {
				stopTracking();
			});

			it("shows a sideways thumb while it pans the lanes", async () => {
				const { container } = mountGraph(4);
				await flush();

				wheelAt(container, 5, { deltaX: 10 });

				expect(sidewaysThumb()).not.toBeNull();
			});

			// A 100px column shows its lanes inside its insets, so over 40 lanes it
			// pans what they run past that, the most a thumb dragged past its
			// track's end can take it.
			it("pans the lanes to their end when the thumb is dragged past it", async () => {
				const { container } = mountGraph(40, { graph: 100 });
				await flush();
				const start = lanesOffset(container);
				wheelAt(container, 5, { deltaX: 10 });

				dragThumbPastItsEnd();
				await tick();

				expect(lanesOffset(container)).toBe(
					start - (40 * LANE_WIDTH - (100 - 2 * COLUMN_PADDING_X)),
				);
			});

			// Branch/Tag 100px wide puts the Graph column 100px into the table,
			// and the table scrolled 40px carries it to 60px from the list's edge.
			// A pan to the lanes' end puts the thumb's far edge on the column's.
			// jsdom lays nothing out, so the list is given a width to be seen in.
			it("lays the thumb under the Graph column wherever the table has scrolled it", async () => {
				const { container } = mountGraph(4, { ref: 100 });
				await flush();
				const viewport = listViewport(container);
				viewport.getBoundingClientRect = () =>
					({ left: 0, right: 700, bottom: 400, width: 700 }) as DOMRect;
				wheelAt(container, 105, { deltaX: 1000 });

				viewport.scrollLeft = 40;
				viewport.dispatchEvent(new Event("scroll"));

				const thumb = sidewaysThumb();
				expect(
					Number.parseFloat(thumb?.style.left ?? "") +
						Number.parseFloat(thumb?.style.width ?? ""),
				).toBeCloseTo(TABLE_INSET_X + 60 + graphWidth);
			});
		});

		describe("when the table fits the list", () => {
			// Nothing can scroll sideways under the pan, so the engine keeps the
			// gesture and scrolls the list down itself.
			it("leaves the gesture to the engine while it pans the lanes", async () => {
				const { container } = mountGraph(4);
				await flush();
				const before = lanesOffset(container);

				const event = wheelAt(container, 5, { deltaX: 30, deltaY: 10 });
				await tick();

				expect({
					prevented: event.defaultPrevented,
					lanes: lanesOffset(container),
				}).toEqual({ prevented: false, lanes: before - 30 });
			});
		});
	});

	// jsdom lays nothing out, so each test says how Message and its summaries lie:
	// how wide the column is, how much of each summary its row shows, and which
	// rows are on screen.
	describe("a sideways wheel over Message", () => {
		// 50 narrow glyphs measure 300px in the stubbed font and 20 measure 120.
		const LONG = "a".repeat(50);
		const SHORT = "b".repeat(20);
		const ONE_LANE = LANE_WIDTH + 2 * COLUMN_PADDING_X;
		const ROW = 28;

		// Branch/Tag is hidden, and Graph is too unless given a width, so Message
		// starts at the list's left edge.
		function mountMessages(
			summaries: string[],
			options: {
				stashes?: string[];
				graph?: number;
				wipMessage?: string;
				refreshedTo?: string[];
			} = {},
		) {
			const commitsOf = (texts: string[], stashes: string[] = []) =>
				[
					...texts.map((summary) => ({ summary, is_stash: false })),
					...stashes.map((summary) => ({ summary, is_stash: true })),
				].map(({ summary, is_stash }, i) =>
					makeCommit({
						oid: `${i}`.repeat(40).slice(0, 40),
						summary,
						is_stash,
						parent_oids: [],
					}),
				);
			const graphWidths =
				options.graph === undefined ? {} : { graph: options.graph };
			installReads({
				commits: commitsOf(summaries, options.stashes),
				override: (cmd, args) => {
					if (cmd === "refresh_commit_graph" && options.refreshedTo)
						return Promise.resolve({
							commits: commitsOf(options.refreshedTo),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					if (cmd !== "prefs_get") return undefined;
					if (args?.key === "column_user_widths:/test/repo")
						return Promise.resolve(graphWidths);
					if (args?.key === "column_visibility")
						return Promise.resolve({
							ref: false,
							graph: options.graph !== undefined,
							message: true,
							diff: true,
							author: true,
							date: true,
							sha: true,
						});
					return undefined;
				},
			});

			return render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					refreshSignal: 0,
					wipCount: options.wipMessage === undefined ? 0 : 1,
					wipMessage: options.wipMessage,
				},
			});
		}

		function summaries(container: HTMLElement): HTMLElement[] {
			return [
				...container.querySelectorAll<HTMLElement>(
					"[data-testid=commit-row-summary]",
				),
			];
		}

		// Message `width` wide, each row showing `shown` of its summary, the rows
		// stacked from the top of the table, and the list showing the part of
		// them from `top` to `bottom`.
		function layOut(
			container: HTMLElement,
			layout: {
				width?: number;
				shown?: number;
				top?: number;
				bottom?: number;
			} = {},
		) {
			const {
				width = MESSAGE_FLOOR,
				shown = 100,
				top = 0,
				bottom = 400,
			} = layout;
			const header = container.querySelector(
				"[data-testid=column-header] > [data-column=message]",
			) as HTMLElement;
			header.getBoundingClientRect = () => ({ width }) as DOMRect;
			listViewport(container).getBoundingClientRect = () =>
				({ top, bottom, left: 0, right: 700, width: 700 }) as DOMRect;
			summaries(container).forEach((summary, row) => {
				summary.getBoundingClientRect = () =>
					({
						top: row * ROW,
						bottom: (row + 1) * ROW,
						width: shown,
					}) as DOMRect;
			});
		}

		// How far a summary's text is moved left.
		function summaryShift(summary: HTMLElement): number {
			const text = summary.firstElementChild;
			if (!(text instanceof HTMLElement)) {
				throw new Error(`no text box in "${summary.textContent}"`);
			}
			return 0 - Number.parseFloat(text.style.marginLeft);
		}

		it("moves every summary by the swipe, a stash's too", async () => {
			const { container } = mountMessages([LONG, SHORT], { stashes: [SHORT] });
			await flush();
			layOut(container);

			wheelAt(container, 50, { deltaX: 30 });
			await tick();

			expect(summaries(container).map(summaryShift)).toEqual([30, 30, 30]);
		});

		// 300px of text shown in 100px runs 200px past its row.
		it("stops where the longest cut summary on screen ends", async () => {
			const { container } = mountMessages([SHORT, LONG]);
			await flush();
			layOut(container);

			wheelAt(container, 50, { deltaX: 1000 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(200);
		});

		// The list mounts rows past its edges; only the first row is on screen.
		it("stops where the summaries on screen end, whatever the rows off it hold", async () => {
			const { container } = mountMessages([SHORT, LONG]);
			await flush();
			layOut(container, { bottom: ROW });

			wheelAt(container, 50, { deltaX: 1000 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(20);
		});

		it("pans from anywhere across a Message column wider than its floor", async () => {
			const { container } = mountMessages([LONG]);
			await flush();
			layOut(container, { width: 400 });

			wheelAt(container, 350, { deltaX: 30 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(30);
		});

		// Graph is hidden, so it lies at the same point, 0px wide.
		it("pans from the first point of Message, which a hidden Graph does not claim", async () => {
			const { container } = mountMessages([LONG]);
			await flush();
			layOut(container);

			wheelAt(container, 0, { deltaX: 30 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(30);
		});

		it("pans with the Graph column shown before it", async () => {
			const { container } = mountMessages([LONG], { graph: ONE_LANE });
			await flush();
			layOut(container);

			wheelAt(container, ONE_LANE + 10, { deltaX: 30 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(30);
		});

		it("leaves the summaries still under a swipe over the next column", async () => {
			const { container } = mountMessages([LONG]);
			await flush();
			layOut(container);

			wheelAt(container, MESSAGE_FLOOR + 5, { deltaX: 30 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(0);
		});

		it("leaves the summaries still under a swipe more vertical than sideways", async () => {
			const { container } = mountMessages([LONG]);
			await flush();
			layOut(container);

			wheelAt(container, 50, { deltaX: 2, deltaY: 30 });
			await tick();

			expect(summaryShift(summaries(container)[0])).toBe(0);
		});

		// Every attribute written under `root` from here on, for a test to read
		// once the pan has been applied.
		function watchWrites(root: Element): () => Node[] {
			const written: Node[] = [];
			const writes = new MutationObserver((records) => {
				written.push(...records.map((record) => record.target));
			});
			writes.observe(root, { attributes: true, subtree: true });

			return () => [
				...written,
				...writes.takeRecords().map((record) => record.target),
			];
		}

		// A property changed on an element every row sits under cost 11ms a step
		// in WebKit, whether or not a rule read it (docs/performance-patterns.md),
		// so a pan writes to each summary's own text and nowhere else.
		it("writes to nothing but the summaries' text as it pans", async () => {
			const { container } = mountMessages([LONG, SHORT]);
			await flush();
			layOut(container);
			const written = watchWrites(screen.getByRole("listbox"));

			wheelAt(container, 50, { deltaX: 30 });
			await tick();

			const texts: (Node | null)[] = summaries(container).map(
				(summary) => summary.firstElementChild,
			);
			const writtenTexts = new Set(
				written().map((node) => texts.indexOf(node)),
			);
			expect([...writtenTexts].sort((x, y) => x - y)).toEqual([0, 1]);
		});

		it("leaves the WIP row where it is", async () => {
			const { container } = mountMessages([LONG], { wipMessage: LONG });
			await flush();
			layOut(container);
			const [wipSummary, commitSummary] = summaries(container);
			const written = watchWrites(wipSummary);

			wheelAt(container, 50, { deltaX: 30 });
			await tick();

			expect({
				wipWrites: written().length,
				commitShift: summaryShift(commitSummary),
			}).toEqual({ wipWrites: 0, commitShift: 30 });
		});

		describe("once the pan has gone further than the summaries now run", () => {
			// The long summary scrolls up out of the list, leaving the short one,
			// which runs 20px past its row.
			it("pulls the summaries back as the list scrolls", async () => {
				const { container } = mountMessages([LONG, SHORT]);
				await flush();
				layOut(container);
				wheelAt(container, 50, { deltaX: 1000 });
				await tick();

				layOut(container, { top: ROW });
				listViewport(container).dispatchEvent(new Event("scroll"));
				await tick();

				expect(summaryShift(summaries(container)[1])).toBe(20);
			});

			// Rows that show 250px of the 300px summary leave 50px to pan.
			it("pulls the summaries back as their rows widen", async () => {
				const list = observeListAt(600);
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);
				wheelAt(container, 50, { deltaX: 1000 });
				await tick();

				layOut(container, { shown: 250 });
				await list.resize(900);

				expect(summaryShift(summaries(container)[0])).toBe(50);
			});

			it("pulls the summaries back when the rows are replaced", async () => {
				const { container, rerender } = mountMessages([LONG], {
					refreshedTo: [SHORT],
				});
				await flush();
				layOut(container);
				wheelAt(container, 50, { deltaX: 1000 });
				await tick();

				await rerender({ refreshSignal: 1 });
				await flush();
				layOut(container);
				await flush();

				expect(summaryShift(summaries(container)[0])).toBe(20);
			});
		});

		describe("when the table scrolls sideways", () => {
			it("takes the gesture while the summaries pan", async () => {
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);
				scrollTableSideways(container);

				const event = wheelAt(container, 50, { deltaX: 30 });

				expect(event.defaultPrevented).toBe(true);
			});

			it("hands the gesture on to the table once the summaries reach their end", async () => {
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);
				scrollTableSideways(container);
				wheelAt(container, 50, { deltaX: 1000 });
				await tick();

				const event = wheelAt(container, 50, { deltaX: 10 });

				expect(event.defaultPrevented).toBe(false);
			});

			it("hands a swipe back toward the start on to the table while the summaries are at their start", async () => {
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);
				scrollTableSideways(container);

				const event = wheelAt(container, 50, { deltaX: -10 });

				expect(event.defaultPrevented).toBe(false);
			});

			it("leaves the gesture to the table when every summary on screen fits", async () => {
				const { container } = mountMessages([SHORT]);
				await flush();
				layOut(container, { shown: 200 });
				scrollTableSideways(container);

				const event = wheelAt(container, 50, { deltaX: 30 });
				await tick();

				expect({
					prevented: event.defaultPrevented,
					shift: summaryShift(summaries(container)[0]),
				}).toEqual({ prevented: false, shift: 0 });
			});
		});

		describe("with the scrollbar tracker running", () => {
			let stopTracking: () => void;

			beforeEach(() => {
				stopTracking = trackScrollActivity();
			});

			afterEach(() => {
				stopTracking();
			});

			it("shows a sideways thumb while it pans the summaries", async () => {
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);

				wheelAt(container, 50, { deltaX: 30 });

				expect(sidewaysThumb()).not.toBeNull();
			});

			it("moves the summaries to their end when the thumb is dragged past it", async () => {
				const { container } = mountMessages([LONG]);
				await flush();
				layOut(container);
				wheelAt(container, 50, { deltaX: 30 });

				dragThumbPastItsEnd();
				await tick();

				expect(summaryShift(summaries(container)[0])).toBe(200);
			});

			// With Graph one lane wide before it, Message runs from that lane's
			// far edge for its floor, and a pan at its end puts the thumb's far
			// edge on Message's.
			it("lays the thumb under the Message column", async () => {
				const { container } = mountMessages([LONG], { graph: ONE_LANE });
				await flush();
				layOut(container);

				wheelAt(container, ONE_LANE + 10, { deltaX: 1000 });

				const thumb = sidewaysThumb();
				expect(
					Number.parseFloat(thumb?.style.left ?? "") +
						Number.parseFloat(thumb?.style.width ?? ""),
				).toBeCloseTo(TABLE_INSET_X + ONE_LANE + MESSAGE_FLOOR);
			});
		});
	});

	describe("column headers", () => {
		function mountHeader(visibility?: Partial<Record<string, boolean>>) {
			installReads({
				override: (cmd, args) =>
					cmd === "prefs_get" && args?.key === "column_visibility"
						? Promise.resolve({
								ref: true,
								graph: true,
								message: true,
								diff: true,
								author: true,
								date: true,
								sha: true,
								...visibility,
							})
						: undefined,
			});

			return render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
		}

		function columnHeader(container: HTMLElement): HTMLElement {
			return container.querySelector(
				"[data-testid=column-header]",
			) as HTMLElement;
		}

		function headerCell(container: HTMLElement, label: string): HTMLElement {
			const header = columnHeader(container);
			const cell = [...header.children].find(
				(c) => c.getAttribute("data-column") === label,
			);
			if (!cell) {
				throw new Error(
					`no header cell for "${label}"; found: ${[...header.children]
						.map((c) => c.getAttribute("data-column"))
						.join(", ")}`,
				);
			}
			return cell as HTMLElement;
		}

		async function drag(handle: Element, dx: number) {
			await fireEvent.mouseDown(handle, { clientX: 500 });
			await fireEvent(
				window,
				new MouseEvent("mousemove", { clientX: 500 + dx }),
			);
			await fireEvent(window, new MouseEvent("mouseup"));
			await flush();
		}

		// The pref file, kept across mounts the way the app keeps it across
		// launches.
		function mountWithPrefs(
			prefs: Map<string, unknown>,
			{
				commits = TEST_COMMITS,
				repoPath = "/test/repo",
				widthsRead = Promise.resolve(),
				failedWidthReads = 0,
				widthsSaved = true,
			} = {},
		) {
			let widthReads = 0;
			installReads({
				commits,
				override: (cmd, args) => {
					const key = args?.key as string;
					if (cmd === "prefs_get" && key.startsWith("column_user_widths:")) {
						if (widthReads++ < failedWidthReads)
							return Promise.reject(new Error("disk unreadable"));

						return widthsRead.then(() => prefs.get(key) ?? null);
					}
					if (cmd === "prefs_get")
						return Promise.resolve(prefs.get(key) ?? null);
					if (cmd === "prefs_set") {
						if (!widthsSaved && key.startsWith("column_user_widths:"))
							return Promise.reject(new Error("disk full"));
						prefs.set(key, args?.value);
						return Promise.resolve(undefined);
					}
					return undefined;
				},
			});

			return render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath,
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
		}

		function resizeHandle(container: HTMLElement, column: string): Element {
			return headerCell(container, column).querySelector(
				"[role=slider]",
			) as Element;
		}

		// The one way back from a user width to the column's fit.
		it("hands a double-clicked column back to its fit", async () => {
			const { container } = mountWithPrefs(new Map());
			await flush();
			const fit = renderedWidth(headerCell(container, "author"));
			await drag(resizeHandle(container, "author"), -60);

			await fireEvent.dblClick(resizeHandle(container, "author"));
			await flush();

			expect(renderedWidth(headerCell(container, "author"))).toBe(fit);
		});

		describe("when the fonts change", () => {
			const installed = {
				interface: INSTALLED_FAMILY,
				monospace: INSTALLED_FAMILY,
			};

			/** What each sized column is laid out by, its header drawn as a word or
			 *  as an icon, and the branch labels as the pills cut them. */
			function layoutOf(container: HTMLElement) {
				const columns = ["ref", "graph", "diff", "author", "date", "sha"];

				return {
					columns: columns.map((column) => ({
						column,
						width: renderedWidth(headerCell(container, column)),
						floor: resizeHandle(container, column).getAttribute(
							"aria-valuemin",
						),
						header: headerCell(container, column).textContent?.trim(),
					})),
					pills: container.querySelector(".overlay-pills")?.textContent,
				};
			}

			it("lays an open graph out as one opened in the new fonts", async () => {
				await drawPageIn(installed);
				const fresh = mountWithPrefs(new Map());
				await flush();
				const expected = layoutOf(fresh.container);
				fresh.unmount();
				await drawPageIn({});
				const { container } = mountWithPrefs(new Map());
				await flush();
				expect(layoutOf(container)).not.toEqual(expected);

				await drawPageIn(installed);

				expect(layoutOf(container)).toEqual(expected);
			});

			it("widens a column the user sized once it is under its new floor", async () => {
				const { container } = mountWithPrefs(new Map());
				await flush();
				await drag(resizeHandle(container, "sha"), 500);
				const handle = resizeHandle(container, "sha");
				const before = handle.getAttribute("aria-valuemin");
				expect(handle).toHaveAttribute("aria-valuenow", before ?? "");

				await drawPageIn(installed);

				const floor = handle.getAttribute("aria-valuemin");
				expect(floor).not.toBe(before);
				expect(handle).toHaveAttribute("aria-valuenow", floor ?? "");
			});

			it("keeps the width of a column the user sized above its new floor", async () => {
				const { container } = mountWithPrefs(new Map());
				await flush();
				await drag(resizeHandle(container, "sha"), -300);
				const dragged = renderedWidth(headerCell(container, "sha"));

				await drawPageIn(installed);

				expect(renderedWidth(headerCell(container, "sha"))).toBe(dragged);
			});
		});

		describe("inside a list of known width", () => {
			const everyColumnShown = {
				ref: true,
				graph: true,
				message: true,
				diff: true,
				author: true,
				date: true,
				sha: true,
			};

			function sizedTotal(container: HTMLElement): number {
				return (["ref", "graph", "diff", "author", "date", "sha"] as const)
					.map((column) =>
						Number.parseFloat(renderedWidth(headerCell(container, column))),
					)
					.reduce((sum, width) => sum + width, 0);
			}

			it("fits the sized columns into what Message's floor leaves of the row", async () => {
				observeListAt(528);
				const { container } = mountWithPrefs(new Map());
				await flush();

				expect(sizedTotal(container)).toBe(
					528 - 2 * TABLE_INSET_X - MESSAGE_FLOOR,
				);
			});

			// A user width sits outside the budget, so the fits yield to it
			// rather than pushing Message under its floor.
			it("narrows the fits to make room for a dragged column", async () => {
				observeListAt(648);
				const { container } = mountWithPrefs(new Map());
				await flush();

				await drag(resizeHandle(container, "ref"), 60);

				expect(sizedTotal(container)).toBe(
					648 - 2 * TABLE_INSET_X - MESSAGE_FLOOR,
				);
			});

			// Message cannot shrink past its floor, so the leading edge of a
			// column right of it stops there rather than leaving the pointer.
			it("stops a right-hand column's drag where Message reaches its floor", async () => {
				observeListAt(1608);
				const { container } = mountWithPrefs(new Map());
				await flush();

				await drag(resizeHandle(container, "diff"), -3000);

				expect(sizedTotal(container)).toBe(
					1608 - 2 * TABLE_INSET_X - MESSAGE_FLOOR,
				);
			});

			it("tells assistive tech the widest Message's floor leaves a right-hand column", async () => {
				observeListAt(1608);
				const { container } = mountWithPrefs(new Map());
				await flush();
				const others = sizedTotal(container);
				const diff = Number.parseFloat(
					renderedWidth(headerCell(container, "diff")),
				);

				expect(resizeHandle(container, "diff")).toHaveAttribute(
					"aria-valuemax",
					`${1608 - 2 * TABLE_INSET_X - MESSAGE_FLOOR - others + diff}`,
				);
			});

			it("stops a key where Message reaches its floor", async () => {
				observeListAt(1608);
				const { container } = mountWithPrefs(new Map());
				await flush();
				await drag(resizeHandle(container, "diff"), -3000);

				await fireEvent.keyDown(resizeHandle(container, "diff"), {
					key: "ArrowLeft",
				});

				expect(sizedTotal(container)).toBe(
					1608 - 2 * TABLE_INSET_X - MESSAGE_FLOOR,
				);
			});

			it("leaves a hidden column out of the budget", async () => {
				observeListAt(1608);
				const wide = mountWithPrefs(new Map());
				await flush();
				const shaFit = renderedWidth(headerCell(wide.container, "sha"));
				wide.unmount();
				observeListAt(608);
				const refHidden = new Map<string, unknown>([
					["column_visibility", { ...everyColumnShown, ref: false }],
				]);

				const { container } = mountWithPrefs(refHidden);
				await flush();

				expect(renderedWidth(headerCell(container, "sha"))).toBe(shaFit);
			});

			it("gives the columns back their fits when the list widens", async () => {
				observeListAt(1608);
				const wide = mountWithPrefs(new Map());
				await flush();
				const fits = sizedTotal(wide.container);
				wide.unmount();
				const list = observeListAt(448);
				const { container } = mountWithPrefs(new Map());
				await flush();

				await list.resize(1608);

				expect(sizedTotal(container)).toBe(fits);
			});
		});

		describe("across a mount", () => {
			it("keeps the width of a column the user dragged", async () => {
				const prefs = new Map<string, unknown>();
				const first = mountWithPrefs(prefs);
				await flush();
				await drag(resizeHandle(first.container, "author"), -60);
				const dragged = renderedWidth(headerCell(first.container, "author"));
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "author"))).toBe(
					dragged,
				);
			});

			// Every column's width used to be stored and restored, so a width the
			// app had fitted came back as though the user had chosen it.
			it("fits a column the user never dragged, whatever width was stored for it", async () => {
				const fresh = mountWithPrefs(new Map());
				await flush();
				const fit = renderedWidth(headerCell(fresh.container, "author"));
				fresh.unmount();

				const stale = mountWithPrefs(
					new Map([["column_widths", { author: 281 }]]),
				);
				await flush();

				expect(renderedWidth(headerCell(stale.container, "author"))).toBe(fit);
			});

			it("fits a double-clicked column again on the next mount", async () => {
				const prefs = new Map<string, unknown>();
				const first = mountWithPrefs(prefs);
				await flush();
				const fit = renderedWidth(headerCell(first.container, "author"));
				await drag(resizeHandle(first.container, "author"), -60);
				await fireEvent.dblClick(resizeHandle(first.container, "author"));
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "author"))).toBe(fit);
			});

			it("keeps the other user widths when one is double-clicked", async () => {
				const prefs = new Map<string, unknown>();
				const first = mountWithPrefs(prefs);
				await flush();
				await drag(resizeHandle(first.container, "ref"), 60);
				const dragged = renderedWidth(headerCell(first.container, "ref"));
				await drag(resizeHandle(first.container, "author"), -60);
				await fireEvent.dblClick(resizeHandle(first.container, "author"));
				await flush();
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "ref"))).toBe(
					dragged,
				);
			});

			// The graph remounts when a diff closes, so a drag can end before the
			// restore has read what to restore.
			it("keeps a stored width when another column is dragged before it is read", async () => {
				const prefs = new Map<string, unknown>([
					["column_user_widths:/test/repo", { ref: 180 }],
				]);
				let read = () => {};
				const widthsRead = new Promise<void>((resolve) => {
					read = resolve;
				});
				const first = mountWithPrefs(prefs, { widthsRead });
				await flush();
				await drag(resizeHandle(first.container, "author"), -60);
				const dragged = renderedWidth(headerCell(first.container, "author"));
				read();
				await flush();
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "ref"))).toBe(
					"180px",
				);
				expect(renderedWidth(headerCell(second.container, "author"))).toBe(
					dragged,
				);
			});

			it("keeps a column dragged before the stored widths are read at the dragged width", async () => {
				const prefs = new Map<string, unknown>([
					["column_user_widths:/test/repo", { author: 150 }],
				]);
				let read = () => {};
				const widthsRead = new Promise<void>((resolve) => {
					read = resolve;
				});
				const { container } = mountWithPrefs(prefs, { widthsRead });
				await flush();
				await drag(resizeHandle(container, "author"), -60);
				const dragged = renderedWidth(headerCell(container, "author"));
				read();
				await flush();

				expect(renderedWidth(headerCell(container, "author"))).toBe(dragged);
			});

			it("fits a column in another repository that the user dragged in one", async () => {
				const prefs = new Map<string, unknown>();
				const first = mountWithPrefs(prefs, { repoPath: "/repo/a" });
				await flush();
				const fit = renderedWidth(headerCell(first.container, "ref"));
				await drag(resizeHandle(first.container, "ref"), 60);
				first.unmount();

				const other = mountWithPrefs(prefs, { repoPath: "/repo/b" });
				await flush();

				expect(renderedWidth(headerCell(other.container, "ref"))).toBe(fit);
			});

			it("leaves the width another open repository stored alone", async () => {
				const prefs = new Map<string, unknown>();
				const a = mountWithPrefs(prefs, { repoPath: "/repo/a" });
				const b = mountWithPrefs(prefs, { repoPath: "/repo/b" });
				await flush();
				await drag(resizeHandle(b.container, "ref"), 40);
				const bWidth = renderedWidth(headerCell(b.container, "ref"));

				await drag(resizeHandle(a.container, "ref"), 60);
				b.unmount();
				const relaunched = mountWithPrefs(prefs, { repoPath: "/repo/b" });
				await flush();

				expect(renderedWidth(headerCell(relaunched.container, "ref"))).toBe(
					bWidth,
				);
			});

			// The graph remounts when a diff closes, so a double-click can come
			// before the restore has read what to restore.
			it("keeps a stored width once another column is double-clicked before it is read", async () => {
				const prefs = new Map<string, unknown>([
					["column_user_widths:/test/repo", { ref: 200 }],
				]);
				let read = () => {};
				const widthsRead = new Promise<void>((resolve) => {
					read = resolve;
				});
				const first = mountWithPrefs(prefs, { widthsRead });
				await flush();
				await fireEvent.dblClick(resizeHandle(first.container, "author"));
				read();
				await flush();
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "ref"))).toBe(
					"200px",
				);
			});

			it("fits a stored column again on the next mount once it was double-clicked", async () => {
				const fresh = mountWithPrefs(new Map());
				await flush();
				const fit = renderedWidth(headerCell(fresh.container, "ref"));
				fresh.unmount();
				const prefs = new Map<string, unknown>([
					["column_user_widths:/test/repo", { ref: 200 }],
				]);
				const first = mountWithPrefs(prefs);
				await flush();
				await fireEvent.dblClick(resizeHandle(first.container, "ref"));
				await flush();
				first.unmount();

				const second = mountWithPrefs(prefs);
				await flush();

				expect(renderedWidth(headerCell(second.container, "ref"))).toBe(fit);
			});

			// A click on a divider is not a drag: the column goes on fitting what
			// the next repository shows.
			it("keeps fitting a column whose divider was only clicked", async () => {
				const prefs = new Map<string, unknown>();
				const first = mountWithPrefs(prefs);
				await flush();
				await drag(resizeHandle(first.container, "author"), 0);
				first.unmount();

				const second = mountWithPrefs(prefs, {
					commits: [
						makeCommit({
							oid: "c".repeat(40),
							author_name: "Grace Brewster Hopper",
						}),
					],
				});
				await flush();
				const clicked = renderedWidth(headerCell(second.container, "author"));
				second.unmount();

				const fresh = mountWithPrefs(new Map(), {
					commits: [
						makeCommit({
							oid: "c".repeat(40),
							author_name: "Grace Brewster Hopper",
						}),
					],
				});
				await flush();

				expect(clicked).toBe(
					renderedWidth(headerCell(fresh.container, "author")),
				);
			});
		});

		describe("when Author is too narrow for a few letters of a name", () => {
			const named = [
				makeCommit({ oid: "c".repeat(40), author_name: "Grace Hopper" }),
			];

			it("shows the avatar alone", async () => {
				const { container } = mountWithPrefs(new Map(), { commits: named });
				await flush();

				await drag(resizeHandle(container, "author"), 3000);

				expect(within(container).getByText("Grace Hopper")).not.toBeVisible();
			});

			it("shows the name again once a few letters fit", async () => {
				const { container } = mountWithPrefs(new Map(), { commits: named });
				await flush();
				await drag(resizeHandle(container, "author"), 3000);

				await drag(resizeHandle(container, "author"), -100);

				expect(within(container).getByText("Grace Hopper")).toBeVisible();
			});
		});

		it.each([
			{ column: "ref", side: "-right-1" },
			{ column: "graph", side: "-right-1" },
			{ column: "diff", side: "-left-1" },
			{ column: "author", side: "-left-1" },
			{ column: "date", side: "-left-1" },
			{ column: "sha", side: "-left-1" },
		])(
			"gives $column a handle of its own at $side",
			async ({ column, side }) => {
				const { container } = mountHeader();
				await flush();

				expect(resizeHandle(container, column)).toHaveClass(side);
			},
		);

		it("gives the column left last by a hidden SHA a handle of its own", async () => {
			const { container } = mountHeader({ sha: false });
			await flush();

			expect(resizeHandle(container, "date")).toHaveClass("-left-1");
		});

		// Message takes what the sized columns leave, so a column left of it
		// moves at its right edge and one right of it at its left edge. The
		// handle sits on the edge that moves, and resizes its own column.
		it.each([
			{ column: "ref", towardEdge: 60 },
			{ column: "graph", towardEdge: 60 },
			{ column: "diff", towardEdge: -60 },
			{ column: "author", towardEdge: -60 },
			{ column: "date", towardEdge: -60 },
			{ column: "sha", towardEdge: -60 },
		])(
			"widens $column by a drag away from its middle",
			async ({ column, towardEdge }) => {
				const { container } = mountHeader();
				await flush();
				const cell = headerCell(container, column);
				const before = Number.parseFloat(renderedWidth(cell));

				await drag(resizeHandle(container, column), towardEdge);

				expect(renderedWidth(cell)).toBe(`${before + 60}px`);
			},
		);

		it.each([
			{ column: "graph", widen: 60, key: "ArrowRight", step: 8 },
			{ column: "graph", widen: 60, key: "ArrowLeft", step: -8 },
			{ column: "author", widen: -60, key: "ArrowRight", step: -8 },
			{ column: "author", widen: -60, key: "ArrowLeft", step: 8 },
		])(
			"moves the edge of $column a step the way $key points",
			async ({ column, widen, key, step }) => {
				const { container } = mountHeader();
				await flush();
				const cell = headerCell(container, column);
				const before = Number.parseFloat(renderedWidth(cell));
				await drag(resizeHandle(container, column), widen);

				await fireEvent.keyDown(resizeHandle(container, column), { key });

				expect(renderedWidth(cell)).toBe(`${before + 60 + step}px`);
			},
		);

		it("stops a key at the floor a drag stops the column at", async () => {
			const { container } = mountHeader();
			await flush();
			const graph = headerCell(container, "graph");
			await drag(resizeHandle(container, "graph"), -500);

			await fireEvent.keyDown(resizeHandle(container, "graph"), {
				key: "ArrowLeft",
			});

			expect(renderedWidth(graph)).toBe(
				`${LANE_WIDTH + 2 * COLUMN_PADDING_X}px`,
			);
		});

		it("keeps the width a key set, as it keeps a dragged one", async () => {
			const prefs = new Map<string, unknown>();
			const { container } = mountWithPrefs(prefs);
			await flush();
			const before = Number.parseFloat(
				renderedWidth(headerCell(container, "author")),
			);

			await fireEvent.keyDown(resizeHandle(container, "author"), {
				key: "ArrowLeft",
			});
			await flush();

			expect(prefs.get("column_user_widths:/test/repo")).toEqual({
				author: before + 8,
			});
		});

		it("reports a column width read it could not make", async () => {
			mountWithPrefs(new Map(), { failedWidthReads: 1 });
			await flush();

			expect(errorsShown()).toEqual([
				"Could not load the graph's column widths",
			]);
		});

		describe("when the stored widths could not be read", () => {
			const stored = () =>
				new Map<string, unknown>([
					["column_user_widths:/test/repo", { ref: 200 }],
				]);

			it("reads them again for a key and keeps them beside the key's width", async () => {
				const prefs = stored();
				const { container } = mountWithPrefs(prefs, { failedWidthReads: 1 });
				await flush();

				await fireEvent.keyDown(resizeHandle(container, "author"), {
					key: "ArrowLeft",
				});
				await flush();

				expect(prefs.get("column_user_widths:/test/repo")).toEqual({
					ref: 200,
					author: Number.parseFloat(
						renderedWidth(headerCell(container, "author")),
					),
				});
			});

			it("stores nothing for a key and reports the save while it still cannot read them", async () => {
				const prefs = stored();
				const { container } = mountWithPrefs(prefs, {
					failedWidthReads: Number.POSITIVE_INFINITY,
				});
				await flush();

				await fireEvent.keyDown(resizeHandle(container, "author"), {
					key: "ArrowLeft",
				});
				await flush();

				expect(prefs.get("column_user_widths:/test/repo")).toEqual({
					ref: 200,
				});
				expect(errorsShown()).toContain(
					"Could not save the graph's column widths",
				);
			});
		});

		it("keeps the width a key set and reports a save it could not make", async () => {
			const { container } = mountWithPrefs(new Map(), { widthsSaved: false });
			await flush();
			const before = Number.parseFloat(
				renderedWidth(headerCell(container, "author")),
			);

			await fireEvent.keyDown(resizeHandle(container, "author"), {
				key: "ArrowLeft",
			});
			await flush();

			expect(errorsShown()).toEqual([
				"Could not save the graph's column widths",
			]);
			expect(renderedWidth(headerCell(container, "author"))).toBe(
				`${before + 8}px`,
			);
		});

		it("names each handle for the column it resizes and states its width and floor", async () => {
			const { container } = mountHeader();
			await flush();
			const graph = headerCell(container, "graph");
			await drag(resizeHandle(container, "graph"), -500);
			await drag(resizeHandle(container, "graph"), 40);

			const handle = within(graph).getByRole("slider", {
				name: "Resize Graph column",
			});

			expect(handle).toHaveAttribute(
				"aria-valuenow",
				`${LANE_WIDTH + 2 * COLUMN_PADDING_X + 40}`,
			);
			expect(handle).toHaveAttribute(
				"aria-valuemin",
				`${LANE_WIDTH + 2 * COLUMN_PADDING_X}`,
			);
			expect(handle).not.toHaveAttribute("aria-valuemax");
		});

		// With a neighbour hidden, the column must still be reachable: the handle
		// belongs to the cell it is drawn on, not to whatever follows it.
		describe("when the neighbouring column is hidden", () => {
			it("still resizes the author column", async () => {
				const { container } = mountHeader({ diff: false, sha: false });
				await flush();
				const author = headerCell(container, "author");
				const before = renderedWidth(author);

				await drag(author.querySelector("[role=slider]") as Element, -40);

				expect(renderedWidth(author)).toBe(
					`${Number.parseFloat(before) + 40}px`,
				);
			});
		});

		// A user width has a floor and no ceiling: however wide the user asks for,
		// the column follows.
		it.each([
			{ column: "ref", towardEdge: 500 },
			{ column: "author", towardEdge: -500 },
			{ column: "graph", towardEdge: 500 },
		])(
			"lets a drag widen the $column column as far as the pointer goes",
			async ({ column, towardEdge }) => {
				const { container } = mountHeader();
				await flush();
				const cell = headerCell(container, column);
				const before = Number.parseFloat(renderedWidth(cell));

				await drag(cell.querySelector("[role=slider]") as Element, towardEdge);

				expect(renderedWidth(cell)).toBe(`${before + 500}px`);
			},
		);

		it("shrinks the graph column to a single lane", async () => {
			const { container } = mountHeader();
			await flush();
			const graph = headerCell(container, "graph");

			await drag(graph.querySelector("[role=slider]") as Element, -500);

			expect(renderedWidth(graph)).toBe(
				`${LANE_WIDTH + 2 * COLUMN_PADDING_X}px`,
			);
		});

		it("shows the header word when the column fits it", async () => {
			const { container } = mountHeader();
			await flush();

			expect(headerCell(container, "author").textContent).toContain("Author");
		});

		// The word would otherwise be clipped mid-glyph by the cell's overflow.
		it("swaps the word for an icon once the column is narrower than it", async () => {
			const { container } = mountHeader();
			await flush();
			const author = headerCell(container, "author");

			await drag(author.querySelector("[role=slider]") as Element, 500);

			expect(author.textContent).not.toContain("Author");
			expect(author.querySelector("svg")).not.toBeNull();
		});

		it("names the column for assistive tech when only the icon shows", async () => {
			const { container } = mountHeader();
			await flush();
			const author = headerCell(container, "author");

			await drag(author.querySelector("[role=slider]") as Element, 500);

			expect(author.getAttribute("title")).toBe("Author");
		});

		// Header and rows are sibling flex containers; they line up only while
		// both read one width per column. A cell holding its own copy moves apart
		// from the other the first time the two are written differently.
		describe("and the rows beneath them", () => {
			function rowCell(container: HTMLElement, column: string): HTMLElement {
				const cell = container.querySelector(
					`[data-testid=commit-row] [data-column=${column}]`,
				);
				if (!cell) throw new Error(`no row cell for "${column}"`);
				return cell as HTMLElement;
			}

			// Message takes what the sized columns leave, so without a floor a
			// narrow list squeezes the commit subject to nothing.
			it("hold Message at its floor", async () => {
				const { container } = mountHeader();
				await flush();

				expect({
					header: headerCell(container, "message").style.minWidth,
					row: rowCell(container, "message").style.minWidth,
				}).toEqual({
					header: `${MESSAGE_FLOOR}px`,
					row: `${MESSAGE_FLOOR}px`,
				});
			});

			it.each(["ref", "graph", "diff", "author", "date", "sha"] as const)(
				"size the %s column from one declaration on the list root",
				async (column) => {
					const { container } = mountHeader();
					await flush();
					const root = container.querySelector("[role=listbox]") as HTMLElement;

					root.style.setProperty(`--column-${column}-width`, "177px");

					expect({
						header: renderedWidth(headerCell(container, column)),
						row: renderedWidth(rowCell(container, column)),
					}).toEqual({ header: "177px", row: "177px" });
				},
			);

			it("inset every column by the same space, so each divider sits midway between two labels and each label stands over its column's content", async () => {
				const { container } = mountHeader();
				await flush();
				const columns = [
					"ref",
					"graph",
					"message",
					"diff",
					"author",
					"date",
					"sha",
				] as const;

				const insets = columns.flatMap((column) => [
					headerCell(container, column).style.padding,
					rowCell(container, column).style.padding,
				]);

				expect(new Set(insets)).toEqual(new Set([`0px ${COLUMN_PADDING_X}px`]));
			});

			// Past the list's width the row is laid out at this, and the surplus
			// scrolls sideways.
			it("are laid out at least as wide as the sized columns and Message's floor", async () => {
				const { container } = mountHeader();
				await flush();
				const sized = (
					["ref", "graph", "diff", "author", "date", "sha"] as const
				).reduce(
					(sum, column) =>
						sum +
						Number.parseFloat(renderedWidth(headerCell(container, column))),
					0,
				);
				const content = container.querySelector(
					".virtual-list-content",
				) as HTMLElement;

				expect(Number.parseFloat(content.style.minWidth)).toBeCloseTo(
					sized + MESSAGE_FLOOR + 2 * TABLE_INSET_X,
					5,
				);
			});

			it("carry the header with them when they scroll sideways", async () => {
				const { container } = mountHeader();
				await flush();
				const viewport = container.querySelector(
					".virtual-list-viewport",
				) as HTMLElement;

				viewport.scrollLeft = 120;
				await fireEvent.scroll(viewport);

				expect(columnHeader(container).scrollLeft).toBe(120);
			});
		});
	});

	describe("mount scroll anchor", () => {
		function detachedPage() {
			return Array.from({ length: 200 }, (_, i) =>
				makeCommit({
					oid: `${i}`.padStart(40, "0"),
					summary: `commit ${i}`,
					in_head_chain: i >= 3,
				}),
			);
		}

		it("stops paging once the head chain is on screen, HEAD detached", async () => {
			const pages = [detachedPage(), []];
			installReads({
				override: (cmd) =>
					cmd === "get_commit_graph"
						? Promise.resolve({
								commits: pages.shift() ?? [],
								max_columns: 1,
								checked: true,
								revision: 1,
							})
						: undefined,
			});

			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("commit 3")).toBeInTheDocument();
			});
			await flush();

			const graphCalls = vi
				.mocked(safeInvoke)
				.mock.calls.filter(([cmd]) => cmd === "get_commit_graph");
			expect(graphCalls).toHaveLength(1);
		});
	});

	describe("refresh backpressure", () => {
		const remoteState = createRemoteState();
		const props = (refreshSignal: number) => ({
			...noReviewCounts(),
			repoPath: "/test/repo",
			remoteState,
			tabActive: true,
			refreshSignal,
		});

		function graphPage(summary: string, oidChar: string) {
			return {
				commits: [makeCommit({ oid: oidChar.repeat(40), summary })],
				max_columns: 1,
				checked: true,
				revision: 1,
			};
		}

		it("admits one refresh and one catch-up", async () => {
			const scheduler = new FakeScheduler();
			const pending: ((page: unknown) => void)[] = [];
			installReads({
				override: (cmd) =>
					cmd === "refresh_commit_graph"
						? new Promise((resolve) => pending.push(resolve))
						: undefined,
			});
			const { rerender } = render(CommitGraph, {
				props: props(0),
				context: new Map([[SCHEDULER, scheduler]]),
			});
			await waitFor(() => {
				expect(screen.getByText("first commit")).toBeInTheDocument();
			});
			await rerender(props(1));
			await flush();
			await rerender(props(2));
			await flush();
			expect(pending).toHaveLength(1);

			pending[0](graphPage("first refresh", "5"));
			await flush();
			expect(pending).toHaveLength(1);

			scheduler.advanceBy(200);
			await flush();
			expect(pending).toHaveLength(2);
			pending[1](graphPage("caught-up refresh", "f"));
			await flush();

			expect(screen.getByText("caught-up refresh")).toBeInTheDocument();
			expect(screen.queryByText("first refresh")).not.toBeInTheDocument();
		});
	});

	// git resolves a bare shorthand under DWIM, which tries refs/tags before
	// refs/heads and refs/remotes. A hostile repo carrying a tag literally named
	// `origin/feature` therefore captures every action aimed at the branch pill
	// reading `origin/feature`. Sending the fully-qualified ref removes the choice.
	describe("ref identity sent to the backend", () => {
		const SHADOWED = makeRef({
			short_name: "origin/feature",
			name: "refs/remotes/origin/feature",
			ref_type: "RemoteBranch",
		});
		const FEATURE = makeRef({
			short_name: "feature",
			name: "refs/heads/feature",
			ref_type: "LocalBranch",
		});
		const HEAD_COMMIT = makeCommit({
			oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
			summary: "main tip",
			is_head: true,
			refs: [
				makeRef({ short_name: "main", ref_type: "LocalBranch", is_head: true }),
			],
		});
		const BRANCH_COMMIT = makeCommit({
			oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
			summary: "topic work",
			refs: [FEATURE],
		});
		const REMOTE_COMMIT = makeCommit({
			oid: "ddd444ddd444ddd4ddd444ddd444ddd4ddd444dd",
			summary: "remote work",
			refs: [SHADOWED],
		});

		async function mountGraph(
			onopenrebaseeditor?: (target: RebasePreviewTarget) => void,
		) {
			installReads({ commits: [HEAD_COMMIT, BRANCH_COMMIT, REMOTE_COMMIT] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					onopenrebaseeditor,
				},
			});
			await screen.findAllByTestId("commit-row");
			await flush();
		}

		async function findPill(label: string) {
			return await screen.findByRole("button", { name: label });
		}

		async function openRowMenu() {
			await mountGraph();
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();
		}

		it("merges the fully-qualified ref, not the shorthand", async () => {
			await openRowMenu();

			await getMenuAction("Merge feature into main")();
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("merge_branch_begin", {
				path: "/test/repo",
				branch: "refs/heads/feature",
			});
		});

		it("rebases onto the fully-qualified ref, not the shorthand", async () => {
			await openRowMenu();

			await getMenuAction("Rebase main onto feature")();
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("rebase_branch", {
				path: "/test/repo",
				ontoBranch: "refs/heads/feature",
			});
		});

		it("checks out a remote branch by the fully-qualified ref", async () => {
			await mountGraph();

			await fireEvent.dblClick(await findPill("origin/feature"));
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith(
				"checkout_remote_branch",
				{ path: "/test/repo", remoteRef: "refs/remotes/origin/feature" },
			);
		});

		it("requests the branch preview with the fully qualified ref", async () => {
			const previews: RebasePreviewTarget[] = [];
			await mountGraph((target) => previews.push(target));

			await fireEvent.contextMenu(await findPill("feature"));
			await flush();
			await getMenuAction("Interactive Rebase feature...")();
			await flush();

			expect(previews).toEqual([
				{ kind: "branch", refName: "refs/heads/feature" },
			]);
		});
	});

	// A scroll-driven page load reads the graph as it was before a rebuild. If it
	// lands after the rebuild, its commits describe a layout that no longer
	// exists, and appending them mixes two graphs in one list.
	//
	// VirtualList renders only a window, so a loaded row is not necessarily in the
	// DOM. What the list holds is observed through scrollToOid, which scrolls only
	// for a commit it can find and pages in more history when it cannot.
	describe("a page load in flight across a rebuild", () => {
		const BATCH = 200;
		const scrollTargets: Element[] = [];
		const originalScrollTo = Element.prototype.scrollTo;

		beforeEach(() => {
			scrollTargets.length = 0;
			Element.prototype.scrollTo = function scrollTo() {
				scrollTargets.push(this);
			};
		});

		afterEach(() => {
			Element.prototype.scrollTo = originalScrollTo;
		});

		// in_head_chain on page one, or the mount anchor effect pages forever
		// looking for the head row and the run never terminates.
		function page(from: number, tag: string) {
			return Array.from({ length: BATCH }, (_, i) =>
				makeCommit({
					oid: oidOf(from + i, tag),
					summary: `${tag} commit ${from + i}`,
					in_head_chain: from === 0,
				}),
			);
		}

		// The tag is in the oid, so a row from the old layout is never mistaken
		// for the row that replaced it at the same index.
		function oidOf(row: number, tag: string) {
			return `${tag}${row}`.padStart(40, "0");
		}

		/** Whether the loaded list holds this commit: scrollToOid scrolls only if
		 *  it can find it, and pages no further once the graph is exhausted. */
		async function isLoaded(
			rendered: Awaited<ReturnType<typeof mountWithPageTwoPending>>["rendered"],
			oid: string,
		) {
			scrollTargets.length = 0;
			await rendered.component.scrollToOid(oid);
			await flush();
			return scrollTargets.length > 0;
		}

		// Page two is held open so the test decides when it lands.
		async function mountWithPageTwoPending() {
			const pending: ((page: unknown) => void)[] = [];
			const oncommitschange = vi.fn<(commits: GraphCommit[]) => void>();
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.offset === 0) {
						return Promise.resolve({
							commits: page(0, "old"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					return new Promise((resolve) => pending.push(resolve));
				},
			});

			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					oncommitschange,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("old commit 0")).toBeInTheDocument();
			});
			// Reaching for a commit page one does not hold starts the page-two load.
			void rendered.component.scrollToOid(oidOf(BATCH, "old"));
			await flush();
			expect(pending).toHaveLength(1);

			return { rendered, pending, oncommitschange };
		}

		function rebuildWith(
			rendered: Awaited<ReturnType<typeof mountWithPageTwoPending>>["rendered"],
		) {
			rendered.component.showGraph({
				commits: page(0, "new"),
				max_columns: 1,
				checked: true,
				revision: 1,
			});
		}

		function resolveStalePage(pending: ((page: unknown) => void)[]) {
			pending[0]({
				commits: page(BATCH, "old"),
				max_columns: 1,
				revision: 1,
				checked: true,
			});
		}

		it("drops a page that describes the graph it replaced", async () => {
			const { rendered, pending, oncommitschange } =
				await mountWithPageTwoPending();

			rebuildWith(rendered);
			await flush();
			// The pre-rebuild request resolves only now.
			resolveStalePage(pending);
			await flush();

			expect(oncommitschange.mock.lastCall?.[0].map(({ oid }) => oid)).toEqual(
				page(0, "new").map(({ oid }) => oid),
			);
		});

		it("still reaches the pages the rebuilt graph does have", async () => {
			const { rendered, pending } = await mountWithPageTwoPending();

			rebuildWith(rendered);
			await flush();
			resolveStalePage(pending);
			await flush();

			// offset must still index the new layout. scrollToOid, still hunting the
			// row it was asked for, re-issues the load, and that request is the one
			// answered here with the new layout's page two.
			pending.at(-1)?.({
				commits: page(BATCH, "new"),
				max_columns: 1,
				checked: true,
				revision: 1,
			});
			await flush();

			expect(await isLoaded(rendered, oidOf(BATCH, "new"))).toBe(true);
		});

		// The watcher, a commit and a checkout all rebuild through refreshSignal,
		// not through a direct showGraph call. This pins the guard on that route.
		it("drops a stale page when the rebuild came from a refresh", async () => {
			const pending: ((page: unknown) => void)[] = [];
			const oncommitschange = vi.fn<(commits: GraphCommit[]) => void>();
			installReads({
				override: (cmd, args) => {
					if (cmd === "refresh_commit_graph") {
						return Promise.resolve({
							commits: page(0, "new"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.offset === 0) {
						return Promise.resolve({
							commits: page(0, "old"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					return new Promise((resolve) => pending.push(resolve));
				},
			});

			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					refreshSignal: 0,
					oncommitschange,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("old commit 0")).toBeInTheDocument();
			});
			void rendered.component.scrollToOid(oidOf(BATCH, "old"));
			await flush();
			expect(pending).toHaveLength(1);

			await rendered.rerender({
				repoPath: "/test/repo",
				tabActive: true,
				refreshSignal: 1,
			});
			await flush();
			resolveStalePage(pending);
			await flush();

			expect(oncommitschange.mock.lastCall?.[0].map(({ oid }) => oid)).toEqual(
				page(0, "new").map(({ oid }) => oid),
			);
		});

		it("appends a page that no rebuild interrupted", async () => {
			const { rendered, pending } = await mountWithPageTwoPending();

			resolveStalePage(pending);
			await flush();

			expect(await isLoaded(rendered, oidOf(BATCH, "old"))).toBe(true);
		});
	});
	// scrollToOid pages until it finds the row it was asked for. Two things can
	// make a page yield nothing: the request rejects, or it lands after a rebuild
	// and the seq guard drops it. Neither grows the list, so a loop that retries
	// until the list grows never stops. The dropped-page case sets no error at
	// all, which is why the bound counts attempts that made no progress rather
	// than attempts that failed.
	describe("scrollToOid hunting a row that never arrives", () => {
		const BATCH = 200;
		// Above any legitimate budget, so hitting it means the loop is unbounded.
		// Without it these tests hang instead of failing.
		const RUNAWAY = 25;
		const originalScrollTo = Element.prototype.scrollTo;

		beforeEach(() => {
			Element.prototype.scrollTo = function scrollTo() {};
		});

		afterEach(() => {
			Element.prototype.scrollTo = originalScrollTo;
		});

		// in_head_chain on page one, or the mount anchor effect pages forever
		// looking for the head row and the run never terminates.
		function page(from: number, tag: string) {
			return Array.from({ length: BATCH }, (_, i) =>
				makeCommit({
					oid: `${tag}${from + i}`.padStart(40, "0"),
					summary: `${tag} commit ${from + i}`,
					in_head_chain: from === 0,
				}),
			);
		}

		const MISSING = "missing".padStart(40, "0");

		async function mounted() {
			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("old commit 0")).toBeInTheDocument();
			});
			return rendered;
		}

		it("stops paging when every page request fails", async () => {
			let attempts = 0;
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.offset === 0) {
						return Promise.resolve({
							commits: page(0, "old"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					attempts += 1;
					// Escape hatch: report history exhausted so a still-unbounded
					// loop terminates and the count below is the assertion.
					if (attempts > RUNAWAY) {
						return Promise.resolve({
							commits: [],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					return Promise.reject(new Error("page unavailable"));
				},
			});
			const rendered = await mounted();

			await rendered.component.scrollToOid(MISSING);
			await flush();

			expect(attempts).toBeLessThan(RUNAWAY);
		});

		it("stops paging when every page is dropped as stale", async () => {
			let attempts = 0;
			let rendered: Awaited<ReturnType<typeof mounted>>;
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.offset === 0 && attempts === 0) {
						return Promise.resolve({
							commits: page(0, "old"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					attempts += 1;
					if (attempts > RUNAWAY) {
						return Promise.resolve({
							commits: [],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					// Rebuild before the page lands, so the seq guard drops it. No
					// error is set on this path -- the list simply does not grow.
					rendered.component.showGraph({
						commits: page(0, "new"),
						max_columns: 1,
						checked: true,
						revision: 1,
					});
					return Promise.resolve({
						commits: page(BATCH, "old"),
						max_columns: 1,
						checked: true,
						revision: 1,
					});
				},
			});
			rendered = await mounted();

			await rendered.component.scrollToOid(MISSING);
			await flush();

			expect(attempts).toBeLessThan(RUNAWAY);
		});

		it("shows the failure and a way to retry once it gives up", async () => {
			let attempts = 0;
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.offset === 0) {
						return Promise.resolve({
							commits: page(0, "old"),
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					attempts += 1;
					if (attempts > RUNAWAY) {
						return Promise.resolve({
							commits: [],
							max_columns: 1,
							checked: true,
							revision: 1,
						});
					}
					return Promise.reject(new Error("page unavailable"));
				},
			});
			const rendered = await mounted();

			await rendered.component.scrollToOid(MISSING);
			await flush();

			expect(screen.getByText("page unavailable")).toBeInTheDocument();
			expect(screen.getByRole("button", { name: "Retry" })).toHaveClass(
				"border-border",
			);
		});
	});
	// A commit thousands of rows down is reached in one request, which the backend
	// answers with every row down to it, rather than one page at a time.
	describe("scrollToOid reaching a commit deep in history", () => {
		const BATCH = 200;
		const TOTAL = 3000;
		const scrollTargets: Element[] = [];
		const originalScrollTo = Element.prototype.scrollTo;

		beforeEach(() => {
			scrollTargets.length = 0;
			Element.prototype.scrollTo = function scrollTo() {
				scrollTargets.push(this);
			};
		});

		afterEach(() => {
			Element.prototype.scrollTo = originalScrollTo;
		});

		function oidOf(row: number) {
			return `${row}`.padStart(40, "0");
		}

		// A jump gets rows through its target or null if the graph doesn't show it.
		function installHistory() {
			const requests: { offset: number; through?: string }[] = [];
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					const offset = Number(args?.offset ?? 0);
					const through =
						typeof args?.through === "string" ? args.through : undefined;
					requests.push({ offset, through });
					const row = through === undefined ? -1 : Number(through);
					if (through !== undefined && row >= TOTAL)
						return Promise.resolve(null);
					const count =
						row >= offset ? Math.max(BATCH, row + BATCH - offset) : BATCH;
					const end = Math.min(TOTAL, offset + count);
					const commits = Array.from({ length: end - offset }, (_, i) =>
						makeCommit({
							oid: oidOf(offset + i),
							summary: `commit ${offset + i}`,
							in_head_chain: offset + i === 0,
						}),
					);
					return Promise.resolve({
						commits,
						max_columns: 1,
						revision: 1,
						checked: true,
					});
				},
			});
			return requests;
		}

		async function mounted() {
			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("commit 0")).toBeInTheDocument();
			});
			await flush();
			scrollTargets.length = 0;
			return rendered;
		}

		it("loads the rows down to the commit in one request", async () => {
			const requests = installHistory();
			const rendered = await mounted();
			const before = requests.length;

			await rendered.component.scrollToOid(oidOf(2500));
			await flush();

			expect(requests.length - before).toBe(1);
			expect(scrollTargets.length).toBeGreaterThan(0);
		});

		it("asks once for a commit the graph does not hold", async () => {
			const requests = installHistory();
			const rendered = await mounted();
			const before = requests.length;

			await rendered.component.scrollToOid(oidOf(TOTAL + 1));
			await flush();

			expect(requests.length - before).toBe(1);
			expect(scrollTargets).toEqual([]);
		});
	});

	describe("rows loaded page by page", () => {
		// The lane, path and pill passes re-read every loaded row on each page, so
		// a row wrapped in reactive state makes every append cost more than the
		// last. Handing the rows on as the backend sent them shows none is wrapped.
		it("hands on the rows the backend sent, not copies of them", async () => {
			const BATCH = 200;
			const served: GraphCommit[] = [];
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					const offset = Number(args?.offset ?? 0);
					const commits = Array.from({ length: BATCH }, (_, i) =>
						makeCommit({
							oid: `${offset + i}`.padStart(40, "0"),
							summary: `commit ${offset + i}`,
						}),
					);
					served.push(...commits);
					return Promise.resolve({
						commits,
						max_columns: 1,
						revision: 1,
						checked: true,
					});
				},
			});
			const oncommitschange = vi.fn<(commits: GraphCommit[]) => void>();
			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					oncommitschange,
				},
			});
			await screen.findByText("commit 0");

			await rendered.component.scrollToOid(`${BATCH}`.padStart(40, "0"));
			await tick();

			const items = oncommitschange.mock.lastCall?.[0] ?? [];
			expect(items.length).toBeGreaterThanOrEqual(2 * BATCH);
			expect(items.every((row, i) => row === served[i])).toBe(true);
		});
	});
	// A rebuild replaces the whole commit list. It must ask the backend for as many
	// rows as the component already holds, or every page the user scrolled through
	// is dropped and the author column re-fits to page one alone.
	describe("a rebuild and already-paged history", () => {
		const BATCH = 200;
		const NARROW_AUTHOR = "Ann";
		const WIDE_AUTHOR = "Wilhelmina Wollstonecraft";

		// in_head_chain on page one, or the mount anchor effect pages forever
		// looking for the head row and the run never terminates.
		function page(from: number, author: string) {
			return Array.from({ length: BATCH }, (_, i) =>
				makeCommit({
					oid: `${from + i}`.padStart(40, "0"),
					summary: `commit ${from + i}`,
					author_name: author,
					in_head_chain: from === 0,
				}),
			);
		}

		function rows(count: number) {
			return Array.from({ length: count }, (_, i) =>
				makeCommit({
					oid: `${i}`.padStart(40, "0"),
					summary: `commit ${i}`,
					author_name: i < BATCH ? NARROW_AUTHOR : WIDE_AUTHOR,
					in_head_chain: i < BATCH,
				}),
			);
		}

		// The backend answers a rebuild with as many rows as the caller says it holds,
		// never fewer than one page. A rebuild that forgets to say gets page one, which
		// is what dropping the caller's depth looks like from here.
		function rebuildOf(available: number): DispatchOverride {
			return (cmd, args) => {
				if (cmd !== "refresh_commit_graph") return undefined;
				const asked = Math.max((args?.loaded as number) ?? 0, BATCH);

				return Promise.resolve({
					commits: rows(Math.min(asked, available)),
					max_columns: 1,
					checked: true,
					revision: 1,
				});
			};
		}

		function authorHeaderWidth(container: HTMLElement): number {
			const header = [...container.querySelectorAll("div")].find(
				(el) => el.firstChild?.textContent?.trim() === "Author",
			) as HTMLElement | undefined;
			if (!header) throw new Error("author header cell not found");
			return Number.parseFloat(renderedWidth(header));
		}

		// Page one holds narrow authors; page two, paged in through loadMore, holds
		// the widest one. This is the state a rebuild arrives in.
		async function mountTwoPages(override?: DispatchOverride) {
			installReads({
				override: (cmd, args) => {
					const own = override?.(cmd, args);
					if (own !== undefined) return own;
					return cmd === "get_commit_graph"
						? Promise.resolve({
								commits:
									args?.offset === 0
										? page(0, NARROW_AUTHOR)
										: args?.offset === BATCH
											? page(BATCH, WIDE_AUTHOR)
											: [],
								max_columns: 1,
								checked: true,
								revision: 1,
							})
						: undefined;
				},
			});

			const rendered = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					refreshSignal: 0,
				},
			});
			await waitFor(() => {
				expect(screen.getByText("commit 0")).toBeInTheDocument();
			});
			// Paging to a commit only page two holds is what drives loadMore.
			await rendered.component.scrollToOid(`${BATCH}`.padStart(40, "0"));
			await flush();

			return rendered;
		}

		it("asks a refresh for as many rows as it already holds", async () => {
			const rendered = await mountTwoPages(rebuildOf(2 * BATCH));

			await rendered.rerender({
				repoPath: "/test/repo",
				tabActive: true,
				refreshSignal: 1,
			});

			await waitFor(() => {
				expect(safeInvoke).toHaveBeenCalledWith("refresh_commit_graph", {
					path: "/test/repo",
					loaded: 2 * BATCH,
				});
			});
		});

		// Whether a row is loaded is not whether it is rendered: the virtual list
		// only mounts its window. Asking the component to scroll to the row makes it
		// page for one it does not hold, so the next request names the loaded depth.
		async function nextRequestedOffset(
			rendered: Awaited<ReturnType<typeof mountTwoPages>>,
			oid: string,
		) {
			vi.mocked(safeInvoke).mockClear();
			void rendered.component.scrollToOid(oid);
			await flush();
			const paged = vi
				.mocked(safeInvoke)
				.mock.calls.find(([cmd]) => cmd === "get_commit_graph");
			return (paged?.[1] as { offset: number } | undefined)?.offset;
		}

		it("keeps every paged-in commit across a refresh", async () => {
			const rendered = await mountTwoPages(rebuildOf(2 * BATCH));

			await rendered.rerender({
				repoPath: "/test/repo",
				tabActive: true,
				refreshSignal: 1,
			});
			await flush();

			// A row from page two is already held, so reaching it pages for nothing.
			expect(
				await nextRequestedOffset(rendered, `${BATCH}`.padStart(40, "0")),
			).toBeUndefined();
		});

		it("consumes active and deferred cached revisions without losing depth or selection", async () => {
			const scheduler = new FakeScheduler();
			const selectedCommitOid = "0".padStart(40, "0");
			const oncommitselect = vi.fn();
			const oncommitschange = vi.fn<(commits: GraphCommit[]) => void>();
			let cacheRevision = 2;
			installReads({
				override: (cmd, args) => {
					if (cmd !== "get_commit_graph") return undefined;
					if (args?.loaded !== undefined) {
						const commits = rows(2 * BATCH);
						commits[0].refs = [
							makeRef({ short_name: `cached-${cacheRevision}` }),
						];
						return Promise.resolve({
							commits,
							max_columns: 1,
							checked: true,
							revision: cacheRevision,
						});
					}
					return Promise.resolve({
						commits:
							args?.offset === 0
								? page(0, NARROW_AUTHOR)
								: args?.offset === BATCH
									? page(BATCH, WIDE_AUTHOR)
									: [],
						max_columns: 1,
						checked: true,
						revision: 1,
					});
				},
			});
			const remoteState = createRemoteState();
			const props = (tabActive: boolean, cachedGraphRevision: number) => ({
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState,
				tabActive,
				cachedGraphRevision,
				selectedCommitOid,
				oncommitselect,
				oncommitschange,
			});
			const rendered = render(CommitGraph, {
				props: props(true, 1),
				context: new Map([[SCHEDULER, scheduler]]),
			});
			await screen.findByText("commit 0");
			await rendered.component.scrollToOid(`${BATCH}`.padStart(40, "0"));
			await tick();
			expect(rendered.component.loadedRows()).toBe(2 * BATCH);

			const selectedRow = () =>
				screen.getByText("commit 0").closest('[data-testid="commit-row"]');
			const cachedReads = () =>
				vi
					.mocked(safeInvoke)
					.mock.calls.filter(
						([cmd, args]) =>
							cmd === "get_commit_graph" && args?.loaded !== undefined,
					);
			const showsRef = (shortName: string) =>
				oncommitschange.mock.calls.some(([items]) =>
					items.some(
						(commit) =>
							commit.oid === selectedCommitOid &&
							commit.refs.some((ref) => ref.short_name === shortName),
					),
				);
			expect(selectedRow()).toHaveAttribute("aria-selected", "true");
			vi.mocked(safeInvoke).mockClear();
			oncommitschange.mockClear();

			// An inactive tab defers the refs-only revision until it is shown.
			await rendered.rerender(props(false, 2));
			expect(cachedReads()).toHaveLength(0);
			await rendered.rerender(props(true, 2));
			scheduler.flush();
			await waitFor(() => {
				expect(cachedReads()).toHaveLength(1);
				expect(showsRef("cached-2")).toBe(true);
			});
			expect(rendered.component.loadedRows()).toBe(2 * BATCH);
			expect(selectedRow()).toHaveAttribute("aria-selected", "true");

			// A later revision is consumed while this same tab remains active.
			cacheRevision = 3;
			await rendered.rerender(props(true, 3));
			await waitFor(() => {
				expect(cachedReads().length + scheduler.pending).toBeGreaterThan(1);
			});
			scheduler.flush();
			await waitFor(() => {
				expect(cachedReads()).toHaveLength(2);
				expect(showsRef("cached-3")).toBe(true);
			});
			expect(cachedReads().map(([, args]) => args)).toEqual([
				{ path: "/test/repo", offset: 0, loaded: 2 * BATCH },
				{ path: "/test/repo", offset: 0, loaded: 2 * BATCH },
			]);
			expect(rendered.component.loadedRows()).toBe(2 * BATCH);
			expect(selectedRow()).toHaveAttribute("aria-selected", "true");
			expect(oncommitselect).not.toHaveBeenCalled();
			expect(
				vi
					.mocked(safeInvoke)
					.mock.calls.filter(([cmd]) => cmd === "refresh_commit_graph"),
			).toHaveLength(0);
		});

		it("keeps the author width the paged-in commits earned", async () => {
			const rendered = await mountTwoPages(rebuildOf(2 * BATCH));
			const widened = authorHeaderWidth(rendered.container);

			await rendered.rerender({
				repoPath: "/test/repo",
				tabActive: true,
				refreshSignal: 1,
			});
			await flush();

			expect(authorHeaderWidth(rendered.container)).toBe(widened);
		});

		// A rebuild that genuinely dropped the widest author's commits must narrow
		// the column to fit what is left. That is correct, not the truncation bug.
		it("narrows the author column when the rebuild really lost those commits", async () => {
			const rendered = await mountTwoPages(rebuildOf(BATCH));
			const widened = authorHeaderWidth(rendered.container);

			await rendered.rerender({
				repoPath: "/test/repo",
				tabActive: true,
				refreshSignal: 1,
			});
			await flush();

			expect(authorHeaderWidth(rendered.container)).toBeLessThan(widened);
		});
	});

	// Every open repository keeps its graph mounted, hidden rather than removed.
	// Two of them declaring the same clip-path id put that id in the document
	// twice, and a reference resolves to whichever came first: collapsing the
	// graph in one tab clipped away another tab's rails, and no amount of
	// scrolling brought them back.
	describe("two graphs mounted at once", () => {
		it("gives each its own clip-path ids", async () => {
			const first = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/first",
					remoteState: createRemoteState(),
					wipCount: 0,
					tabActive: true,
				},
			});
			const second = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/second",
					remoteState: createRemoteState(),
					wipCount: 0,
					tabActive: true,
				},
			});
			await flush();

			const ids = (root: HTMLElement) =>
				[...root.querySelectorAll("clipPath")].map((node) => node.id);

			expect(ids(first.container)).not.toHaveLength(0);
			expect(ids(first.container)).not.toEqual(
				expect.arrayContaining(ids(second.container)),
			);
		});

		it("points each graph at its own clip path", async () => {
			const { container } = render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/only",
					remoteState: createRemoteState(),
					wipCount: 0,
					tabActive: true,
				},
			});
			await flush();

			const declared = [...container.querySelectorAll("clipPath")].map(
				(n) => n.id,
			);
			const referenced = [...container.querySelectorAll("[clip-path]")].map(
				(n) => n.getAttribute("clip-path")?.slice(5, -1) ?? "",
			);

			expect(referenced).not.toHaveLength(0);
			for (const ref of referenced) expect(declared).toContain(ref);
		});
	});

	// The unit tests of openingScrollTop pin the arithmetic. This pins that the
	// graph opens through it, with HEAD far enough down that centring it would
	// scroll the WIP row off the top.
	describe("where the graph opens", () => {
		const tops: number[] = [];
		const originalScrollTo = Element.prototype.scrollTo;

		beforeEach(() => {
			stubLayout({ width: 900, height: 600 });
			tops.length = 0;
			Element.prototype.scrollTo = function scrollTo(
				options?: ScrollToOptions | number,
			) {
				if (typeof options === "object" && options.top !== undefined)
					tops.push(options.top);
			};
		});

		afterEach(() => {
			Element.prototype.scrollTo = originalScrollTo;
			restoreLayout();
		});

		it("stays at the top while HEAD's row is on the first screen", async () => {
			const tips = Array.from({ length: 12 }, (_, i) =>
				makeCommit({
					oid: `${i}`.padStart(40, "c"),
					summary: `tip ${i}`,
				}),
			);
			const head = makeCommit({
				oid: "d".repeat(40),
				summary: "head",
				is_head: true,
				in_head_chain: true,
			});
			installReads({ commits: [...tips, head] });

			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					wipCount: 1,
				},
			});

			await waitFor(() => expect(tops).not.toHaveLength(0));
			expect(tops).toEqual([0]);
		});
	});

	describe("reset from a commit's menu", () => {
		const HEAD_COMMIT = makeCommit({
			oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
			summary: "main tip",
			is_head: true,
			refs: [
				makeRef({ short_name: "main", ref_type: "LocalBranch", is_head: true }),
			],
		});
		const TARGET = makeCommit({
			oid: "bbb222bbb222bbb2bbb222bbb222bbb2bbb222bb",
			short_oid: "bbb222b",
			summary: "older work",
		});

		it("names the branch it moves and the commit it moves it to", async () => {
			installReads({ commits: [HEAD_COMMIT, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Hard")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringMatching(/^Reset main to bbb222b "older work"\?/),
				expect.anything(),
			);
		});

		// The target need not be an ancestor, so the warning says what the branch
		// ends up holding rather than which commits come after the target.
		it("warns that a hard reset leaves the branch with the target's history", async () => {
			installReads({ commits: [HEAD_COMMIT, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Hard")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringContaining(
					"leaves main with only the history of bbb222b.",
				),
				expect.anything(),
			);
		});

		it("warns that a hard reset deletes new files that were only staged", async () => {
			installReads({ commits: [HEAD_COMMIT, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Hard")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringContaining(
					"Hard reset discards your uncommitted changes to tracked files and deletes new files you staged but never committed. Neither can be recovered. Untracked files stay.",
				),
				expect.anything(),
			);
		});

		it("names the checked-out branch even when its tip is not among the loaded rows", async () => {
			const OTHER = makeCommit({
				oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
				short_oid: "ccc333c",
				summary: "newer work elsewhere",
			});
			installReads({ commits: [OTHER, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					headBranch: "main",
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Mixed")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringMatching(/^Reset main to bbb222b "older work"\?/),
				expect.anything(),
			);
		});

		it("names HEAD as what moves when no branch is checked out", async () => {
			const detached = makeCommit({
				oid: HEAD_COMMIT.oid,
				summary: "detached tip",
				is_head: true,
			});
			installReads({ commits: [detached, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Soft")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringMatching(/^Reset HEAD to bbb222b "older work"\?/),
				expect.anything(),
			);
		});

		async function resetMessage(
			commits: GraphCommit[],
			headBranch?: string,
		): Promise<string> {
			installReads({ commits });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					headBranch,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Mixed")();
			await flush();

			return vi.mocked(ask).mock.calls[0][0];
		}

		it("names the branch the loaded history shows checked out when the branch list has not caught up", async () => {
			const message = await resetMessage([HEAD_COMMIT, TARGET], "feature");

			expect(message).toMatch(/^Reset main to bbb222b/);
		});

		it("names HEAD when the loaded history shows it detached and the branch list has not caught up", async () => {
			const detached = makeCommit({ oid: HEAD_COMMIT.oid, is_head: true });

			const message = await resetMessage([detached, TARGET], "main");

			expect(message).toMatch(/^Reset HEAD to bbb222b/);
		});

		it("shows line breaks and direction controls in the branch and summary as marks", async () => {
			const head = makeCommit({
				oid: HEAD_COMMIT.oid,
				is_head: true,
				refs: [
					makeRef({
						short_name: "ma\u202Ein",
						ref_type: "LocalBranch",
						is_head: true,
					}),
				],
			});
			const target = makeCommit({
				oid: TARGET.oid,
				short_oid: "bbb222b",
				summary: "older\u2028work",
			});

			const message = await resetMessage([head, target]);

			expect(message).toMatch(
				/^Reset ma\uFFFDin to bbb222b "older\uFFFDwork"\?/,
			);
		});

		it("says a soft reset leaves unstaged changes unstaged", async () => {
			installReads({ commits: [HEAD_COMMIT, TARGET] });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();

			await getMenuAction("Soft")();
			await flush();

			expect(vi.mocked(ask)).toHaveBeenCalledWith(
				expect.stringContaining(
					"Soft reset keeps your files as they are. The difference from bbb222b shows as staged, and unstaged changes stay unstaged.",
				),
				expect.anything(),
			);
		});
	});

	describe("copying a commit's message", () => {
		it("copies the message as written, where the summary joined its lines", async () => {
			const commit = makeCommit({
				oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
				summary: "Fix the parser for empty rows",
				is_head: true,
			});
			installReads({
				commits: [commit],
				override: (cmd) =>
					cmd === "get_commit_detail"
						? Promise.resolve({
								message:
									"Fix the parser\nfor empty rows\n\n  It dropped them.\n",
							})
						: undefined,
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[0]);
			await flush();

			await getMenuAction("Copy Message")();

			await waitFor(() =>
				expect(vi.mocked(writeText)).toHaveBeenCalledWith(
					"Fix the parser\nfor empty rows\n\n  It dropped them.",
				),
			);
		});
	});

	describe("a right click", () => {
		function columnsOffered(): string[] {
			return vi
				.mocked(CheckMenuItem.new)
				.mock.calls.map(([options]) => options.text);
		}

		async function mountGraph() {
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await screen.findAllByTestId("commit-row");
			await flush();
		}

		function headerBar(): Element {
			const bar = screen.getByTestId("column-header").parentElement;
			if (!bar) throw new Error("the column header has no bar around it");

			return bar;
		}

		it("on the column header offers the columns, in place of the native menu", async () => {
			await mountGraph();

			const unhandled = await fireEvent.contextMenu(screen.getByText("Author"));
			await flush();

			expect(unhandled).toBe(false);
			expect(columnsOffered()).toEqual([
				"Branch/Tag",
				"Graph",
				"Message",
				"Diff",
				"Author",
				"Date",
				"SHA",
			]);
		});

		it("on the column header shows the menu of columns", async () => {
			await mountGraph();

			await fireEvent.contextMenu(screen.getByText("Author"));
			await flush();

			expect(menusShown).toEqual([true]);
		});

		it("on the header bar's own padding offers the columns", async () => {
			await mountGraph();

			await fireEvent.contextMenu(headerBar());
			await flush();

			expect(columnsOffered()).toHaveLength(7);
		});

		it("on a commit offers no columns", async () => {
			await mountGraph();

			await fireEvent.contextMenu(screen.getAllByTestId("commit-row")[1]);
			await flush();

			expect(columnsOffered()).toEqual([]);
		});
	});

	describe("a ref pill under the pointer", () => {
		const MAIN = makeRef({
			short_name: "main",
			name: "refs/heads/main",
			ref_type: "LocalBranch",
			is_head: true,
		});
		const REMOTE = makeRef({
			short_name: "origin/topic",
			name: "refs/remotes/origin/topic",
			ref_type: "RemoteBranch",
		});
		const TAG = makeRef({
			short_name: "v1.0.0",
			name: "refs/tags/v1.0.0",
			ref_type: "Tag",
		});
		const LONG = makeRef({
			short_name: "feature/a-name-far-too-long-for-the-column-it-sits-in",
			name: "refs/heads/feature/a-name-far-too-long-for-the-column-it-sits-in",
			ref_type: "LocalBranch",
		});
		const OID = "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa";

		async function mountWith(refs: ReturnType<typeof makeRef>[]) {
			installReads({
				commits: [
					makeCommit({ oid: OID, summary: "tip", is_head: true, refs }),
				],
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await screen.findAllByTestId("commit-row");
			await flush();
		}

		async function hoverPill(label: string) {
			await fireEvent.mouseEnter(
				await screen.findByRole("button", { name: label }),
			);
		}

		function listedRefs() {
			return screen
				.getAllByRole("menuitem")
				.map((ref) => ref.getAttribute("aria-label"));
		}

		it("lists every ref of a commit that holds more than one", async () => {
			await mountWith([MAIN, REMOTE]);

			await hoverPill("main");

			expect(
				screen.getByRole("menu", { name: "Refs on this commit" }),
			).toBeInTheDocument();
			expect(listedRefs()).toEqual(["main", "origin/topic"]);
		});

		it("opens nothing over a single ref whose name fits", async () => {
			await mountWith([MAIN]);

			await hoverPill("main");

			expect(screen.queryByRole("menu")).not.toBeInTheDocument();
		});

		it("checks out a listed branch on a double click", async () => {
			await mountWith([MAIN, REMOTE]);
			await hoverPill("main");

			await fireEvent.dblClick(
				screen.getByRole("menuitem", { name: "origin/topic" }),
			);
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith(
				"checkout_remote_branch",
				{ path: "/test/repo", remoteRef: "refs/remotes/origin/topic" },
			);
		});

		it("opens a listed ref's own menu on a right click", async () => {
			await mountWith([MAIN, REMOTE]);
			await hoverPill("main");

			await fireEvent.contextMenu(
				screen.getByRole("menuitem", { name: "origin/topic" }),
			);
			await flush();

			expect([...menuActions.keys()]).toContain("Checkout origin/topic");
		});

		it("checks nothing out on a double click of a tag", async () => {
			await mountWith([TAG]);
			vi.mocked(safeInvoke).mockClear();

			await fireEvent.dblClick(
				await screen.findByRole("button", { name: "v1.0.0" }),
			);
			await flush();

			expect(vi.mocked(safeInvoke)).not.toHaveBeenCalled();
		});

		it("shows the whole name of a ref the column cut short", async () => {
			await mountWith([LONG]);

			await hoverPill(LONG.short_name);

			expect(
				screen.getByRole("menu", { name: "Full name of this ref" }),
			).toHaveTextContent(LONG.short_name);
		});

		it("checks out a branch on a double click of its whole name", async () => {
			await mountWith([LONG]);
			await hoverPill(LONG.short_name);

			await fireEvent.dblClick(
				screen.getByRole("menuitem", { name: LONG.short_name }),
			);
			await flush();

			expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("checkout_branch", {
				path: "/test/repo",
				branchName: LONG.short_name,
			});
		});

		it("leaves keyboard focus on the list when the whole name is pressed", async () => {
			await mountWith([LONG]);
			await hoverPill(LONG.short_name);

			screen.getByRole("menuitem", { name: LONG.short_name }).focus();

			expect(screen.getByRole("listbox")).toHaveFocus();
		});

		it("opens the ref's menu on a right click of its whole name", async () => {
			await mountWith([LONG]);
			await hoverPill(LONG.short_name);

			await fireEvent.contextMenu(
				screen.getByRole("menuitem", { name: LONG.short_name }),
			);
			await flush();

			expect([...menuActions.keys()]).toContain(`Checkout ${LONG.short_name}`);
		});
	});

	describe("the uncommitted-changes row", () => {
		async function mountWithWip(
			props: { selectedCommitOid?: string; compareOids?: Set<string> } = {},
		) {
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					wipCount: 1,
					...props,
				},
			});
			await screen.findByText("first commit");

			return screen.getByText("// WIP").closest('[data-testid="commit-row"]');
		}

		it("shows as selected while no commit is", async () => {
			const row = await mountWithWip();

			expect(row).toHaveAttribute("aria-selected", "true");
		});

		it("shows as unselected while a commit is", async () => {
			const row = await mountWithWip({
				selectedCommitOid: TEST_COMMITS[0].oid,
			});

			expect(row).toHaveAttribute("aria-selected", "false");
		});

		it("shows as unselected while two commits are compared", async () => {
			const row = await mountWithWip({
				compareOids: new Set([TEST_COMMITS[0].oid, TEST_COMMITS[1].oid]),
			});

			expect(row).toHaveAttribute("aria-selected", "false");
		});
	});

	describe("the commits", () => {
		const LANE = makeRef({ short_name: "main", ref_type: "LocalBranch" });
		const ON_A_NAMED_LANE = [
			makeCommit({
				oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
				summary: "first commit",
				lane_ref: LANE,
			}),
		];

		async function mountGraph(selectedCommitOid?: string) {
			installReads({ commits: ON_A_NAMED_LANE });
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
					selectedCommitOid,
				},
			});
			await flush();

			return await screen.findByTestId("commit-row");
		}

		it("are the options of the list", async () => {
			const row = await mountGraph();

			expect(screen.getByRole("listbox")).toContainElement(row);
			expect(row).toHaveAttribute("role", "option");
		});

		it("mark the selected one", async () => {
			const row = await mountGraph(ON_A_NAMED_LANE[0].oid);

			expect(row).toHaveAttribute("aria-selected", "true");
		});

		it("name the lane of the one under the pointer", async () => {
			const row = await mountGraph();

			await fireEvent.mouseEnter(row);

			expect(screen.getByText(/^main/)).toBeInTheDocument();
		});

		it("fade the lane's name through its colour, which paints in place at any zoom", async () => {
			const row = await mountGraph();

			await fireEvent.mouseEnter(row);

			expect(screen.getByText(/^main/).style.color).toMatch(
				/^color-mix\(in oklch, var\(--lane-\d\) 50%, transparent\)$/,
			);
		});

		it("give the lane's name nothing to press", async () => {
			const row = await mountGraph();

			await fireEvent.mouseEnter(row);

			expect(
				screen.queryByRole("button", { name: /^main/ }),
			).not.toBeInTheDocument();
		});

		it("stop naming the lane once the pointer leaves", async () => {
			const row = await mountGraph();
			await fireEvent.mouseEnter(row);

			await fireEvent.mouseLeave(row);

			expect(screen.queryByText(/^main/)).not.toBeInTheDocument();
		});
	});

	describe("checking out or creating a branch", () => {
		const REMOTE = makeRef({
			short_name: "origin/topic",
			name: "refs/remotes/origin/topic",
			ref_type: "RemoteBranch",
		});
		const LOCAL = makeRef({
			short_name: "feature",
			name: "refs/heads/feature",
			ref_type: "LocalBranch",
		});
		const HEAD_COMMIT = makeCommit({
			oid: "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa",
			summary: "main tip",
			is_head: true,
			refs: [
				makeRef({ short_name: "main", ref_type: "LocalBranch", is_head: true }),
			],
		});
		const LOCAL_COMMIT = makeCommit({
			oid: "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc",
			summary: "local work",
			refs: [LOCAL],
		});
		const REMOTE_COMMIT = makeCommit({
			oid: "ddd444ddd444ddd4ddd444ddd444ddd4ddd444dd",
			summary: "remote work",
			refs: [REMOTE],
		});
		const CONFLICT = { code: "dirty_workdir", message: "would overwrite" };

		async function mountAnswering(
			cmd: CommandName,
			answer: () => Promise<unknown>,
		) {
			installReads({
				commits: [HEAD_COMMIT, LOCAL_COMMIT, REMOTE_COMMIT],
				override: (called) => (called === cmd ? answer() : undefined),
			});
			render(CommitGraph, {
				props: {
					...noReviewCounts(),
					repoPath: "/test/repo",
					remoteState: createRemoteState(),
					tabActive: true,
				},
			});
			await screen.findAllByTestId("commit-row");
			await flush();
			_resetToasts();
		}

		async function doubleClick(label: string) {
			await fireEvent.dblClick(
				await screen.findByRole("button", { name: label }),
			);
			await flush();
		}

		async function createBranchFromRow(name: string) {
			const rows = await screen.findAllByTestId("commit-row");
			await fireEvent.contextMenu(rows[1]);
			await flush();
			await getMenuAction("Create Branch...")();
			await flush();
			await fireEvent.input(screen.getByLabelText(/Branch name/), {
				target: { value: name },
			});
			await fireEvent.click(
				screen.getByRole("button", { name: "Create branch" }),
			);
			await flush();
		}

		it("toasts the local branch it checked out", async () => {
			await mountAnswering("checkout_branch", () => Promise.resolve());

			await doubleClick("feature");

			expect(toasted()).toEqual([
				{ message: "Checked out feature", kind: "success" },
			]);
		});

		it("toasts the local branch a remote checkout landed on", async () => {
			await mountAnswering("checkout_remote_branch", () =>
				Promise.resolve("landed"),
			);

			await doubleClick("origin/topic");

			expect(toasted()).toEqual([
				{ message: "Checked out landed", kind: "success" },
			]);
		});

		it("toasts the branch it created", async () => {
			await mountAnswering("create_branch", () => Promise.resolve());

			await createBranchFromRow("fresh");

			expect(toasted()).toEqual([
				{ message: "Checked out fresh", kind: "success" },
			]);
		});

		it("toasts the commit it checked out", async () => {
			await mountAnswering("checkout_commit", () => Promise.resolve());
			vi.mocked(ask).mockResolvedValue(true);
			const rows = await screen.findAllByTestId("commit-row");

			await fireEvent.contextMenu(rows[1]);
			await flush();
			await getMenuAction("Checkout Commit...")();
			await flush();

			expect(toasted()).toEqual([
				{ message: `Checked out ${LOCAL_COMMIT.short_oid}`, kind: "success" },
			]);
		});

		describe("when uncommitted changes conflict", () => {
			it("says so for a local checkout", async () => {
				await mountAnswering("checkout_branch", () => Promise.reject(CONFLICT));

				await doubleClick("feature");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a remote checkout", async () => {
				await mountAnswering("checkout_remote_branch", () =>
					Promise.reject(CONFLICT),
				);

				await doubleClick("origin/topic");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a commit checked out detached", async () => {
				await mountAnswering("checkout_commit", () => Promise.reject(CONFLICT));
				vi.mocked(ask).mockResolvedValue(true);
				const rows = await screen.findAllByTestId("commit-row");

				await fireEvent.contextMenu(rows[1]);
				await flush();
				await getMenuAction("Checkout Commit...")();
				await flush();

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});

			it("says so for a branch it was asked to create", async () => {
				await mountAnswering("create_branch", () => Promise.reject(CONFLICT));

				await createBranchFromRow("fresh");

				expect(errorsShown()).toEqual([CHECKOUT_CONFLICT_MESSAGE]);
			});
		});
	});
});

// The graph runs the same ref and stash actions as the sidebar, so a failure
// reads the same wherever the user started it.
describe("CommitGraph ref and stash actions", () => {
	const OID = "aaa111aaa111aaa1aaa111aaa111aaa1aaa111aa";
	const STASH_OID = "ccc333ccc333ccc3ccc333ccc333ccc3ccc333cc";

	async function mountFailing(
		cmd: CommandName,
		commit: ReturnType<typeof makeCommit>,
	) {
		vi.mocked(ask).mockResolvedValue(true);
		installReads({
			commits: [commit],
			override: (called) => {
				if (called === "list_stashes")
					return Promise.resolve([{ oid: STASH_OID }]);
				if (called === "list_remotes") return Promise.resolve(["origin"]);
				if (called === cmd)
					return Promise.reject({ code: "git_error", message: "it failed" });
				return undefined;
			},
		});
		render(CommitGraph, {
			props: {
				...noReviewCounts(),
				repoPath: "/test/repo",
				remoteState: createRemoteState(),
				tabActive: true,
			},
		});
		await screen.findAllByTestId("commit-row");
		await flush();
	}

	async function chooseOnPill(item: string, label: string) {
		await fireEvent.contextMenu(
			await screen.findByRole("button", { name: label }),
		);
		await flush();
		await getMenuAction(item)();
		await flush();
	}

	it("reports a failed remote branch delete in a toast", async () => {
		const remote = makeRef({
			short_name: "origin/topic",
			name: "refs/remotes/origin/topic",
			ref_type: "RemoteBranch",
		});
		await mountFailing(
			"delete_remote_branch",
			makeCommit({ oid: OID, is_head: true, refs: [remote] }),
		);

		await chooseOnPill("Delete", "origin/topic");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed tag delete in a toast", async () => {
		const tag = makeRef({
			short_name: "v1.0",
			name: "refs/tags/v1.0",
			ref_type: "Tag",
		});
		await mountFailing(
			"delete_tag",
			makeCommit({ oid: OID, is_head: true, refs: [tag] }),
		);

		await chooseOnPill("Delete v1.0 locally", "v1.0");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed tag push in a toast", async () => {
		const tag = makeRef({
			short_name: "v1.0",
			name: "refs/tags/v1.0",
			ref_type: "Tag",
		});
		await mountFailing(
			"push_tag",
			makeCommit({ oid: OID, is_head: true, refs: [tag] }),
		);

		await chooseOnPill("Push v1.0 to origin", "v1.0");

		expect(errorsShown()).toEqual(["it failed"]);
	});

	it("reports a failed push of a branch that is not checked out", async () => {
		const feature = makeRef({
			short_name: "feature",
			name: "refs/heads/feature",
			ref_type: "LocalBranch",
		});
		await mountFailing(
			"push_branch",
			makeCommit({ oid: OID, is_head: true, refs: [feature] }),
		);

		await chooseOnPill("Push feature", "feature");

		expect(errorsShown()).toEqual(["it failed"]);
		expect(vi.mocked(safeInvoke)).toHaveBeenCalledWith("push_branch", {
			path: "/test/repo",
			branch: "feature",
			publish: false,
		});
	});

	it("reports a failed stash pop in a toast", async () => {
		await mountFailing(
			"stash_pop",
			makeCommit({ oid: STASH_OID, summary: "On main: wip", is_stash: true }),
		);
		const [row] = await screen.findAllByTestId("commit-row");

		await fireEvent.contextMenu(row);
		await flush();
		await getMenuAction("Pop")();
		await flush();

		expect(errorsShown()).toEqual(["it failed"]);
	});
});
