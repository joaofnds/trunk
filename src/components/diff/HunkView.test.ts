import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import { restoreLayout, stubLayout } from "../../__tests__/helpers/layout-stub";
import { commentingLeaf } from "../../__tests__/helpers/review-props.js";
import {
	nextSelectionChange,
	selectText,
} from "../../__tests__/helpers/selected-code.js";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import { describeThreadedCommentActions } from "../../__tests__/helpers/threaded-comment-actions.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import { POINTER_REST_MS } from "../../lib/code-hover.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff-rows.js";
import { safeInvoke } from "../../lib/invoke.js";
import type { LineAuthor } from "../../lib/line-author.js";
import { LineCredit } from "../../lib/line-credit.svelte.js";
import {
	disablePerf,
	enablePerf,
	flushPerf,
	type PerfSink,
} from "../../lib/perf.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import type { DiffSides } from "../../lib/shown-file.js";
import { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import { SHOW_DELAY_MS } from "../../lib/tooltip.js";
import type { DiffLine, FileDiff } from "../../lib/types.js";
import HunkView from "./HunkView.svelte";
import type { CharactersHistory } from "./SelectionActions.svelte";

// Command-aware safeInvoke dispatcher, matching ReviewPanel.test.ts's pattern:
// the threaded comment actions route through safeInvoke via
// review-comment-actions.ts, so asserting on it exercises the real wiring
// instead of a mock on a module this project owns.
vi.mock("../../lib/invoke.js", async () => {
	const actual = await vi.importActual<typeof import("../../lib/invoke.js")>(
		"../../lib/invoke.js",
	);
	return { ...actual, safeInvoke: vi.fn() };
});

// jsdom reports a zero-height viewport, which renders no rows at all through a
// virtual list. Every case here needs a pane with a real box.
beforeEach(() => stubLayout({ width: 900, height: 400 }));
afterEach(restoreLayout);

function contextLines(count: number, from = 1): DiffLine[] {
	return Array.from({ length: count }, (_, index) => ({
		origin: "Context" as const,
		content: `line ${from + index}`,
		old_lineno: from + index,
		new_lineno: from + index,
		spans: [],
	}));
}

function fileOf(path: string, lines: DiffLine[]): FileDiff {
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
				header: `@@ -1,${lines.length} +1,${lines.length} @@`,
				old_start: 1,
				old_lines: lines.length,
				new_start: 1,
				new_lines: lines.length,
				lines,
			},
		],
	};
}

const oneHunk = fileOf("src/main.ts", [
	{
		origin: "Context",
		content: "context before",
		old_lineno: 10,
		new_lineno: 10,
		spans: [],
	},
	{
		origin: "Add",
		content: "added one",
		old_lineno: null,
		new_lineno: 11,
		spans: [],
	},
]);

const changesOnly = (line: DiffLine) => line.origin !== "Context";

function defaultProps(overrides: Record<string, unknown> = {}) {
	return {
		...commentingLeaf,
		folds: new ThreadFolds(),
		fileDiffs: [oneHunk],
		selectedPath: "src/main.ts",
		diffKind: "unstaged" as const,
		hunkOperationInFlight: false,
		ignoreWhitespace: false,
		showInvisibles: false,
		wordWrap: false,
		selectedHunkKey: null,
		selectedLineIndices: new Set<number>(),
		selectedCount: 0,
		selectedChangeCount: 0,
		isMerge: false,
		collapsedFiles: new Set<string>(),
		onfilecollapsetoggle: vi.fn(),
		onlineclick: vi.fn(),
		onlinemousedown: vi.fn(),
		onstagehunk: vi.fn(),
		onunstagehunk: vi.fn(),
		ondiscardhunk: vi.fn(),
		onstagelines: vi.fn(),
		onunstagelines: vi.fn(),
		ondiscardlines: vi.fn(),
		oncommentlines: vi.fn(),
		oncommenthunk: vi.fn(),
		selectionActions: null,
		oncommentselection: vi.fn(),
		credit: null,
		onopencredit: () => {},
		repoPath: "/repo",
		takesComments: true,
		selectsLine: () => true,
		viewComments: [],
		...overrides,
	};
}

function scrollTo(container: Element, top: number): void {
	const viewport = container.querySelector(
		".exact-virtual-viewport",
	) as HTMLElement;
	viewport.scrollTop = top;
	viewport.dispatchEvent(new Event("scroll"));
}

describe("HunkView", () => {
	it("shows separate scopes when a selected context line can only be commented on", () => {
		render(HunkView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([0, 1]),
				selectedCount: 2,
				selectedChangeCount: 1,
			}),
		});

		const review = within(
			screen.getByRole("group", { name: "2 lines actions" }),
		);
		const change = within(
			screen.getByRole("group", { name: "1 line actions" }),
		);
		expect(review.getByText("2 lines")).toBeVisible();
		expect(
			review.getByRole("button", { name: "Comment Lines (2)" }),
		).toBeVisible();
		expect(change.getByText("1 line")).toBeVisible();
		expect(
			change.getByRole("button", { name: "Discard Lines (1)" }),
		).toBeVisible();
		expect(
			change.getByRole("button", { name: "Stage Lines (1)" }),
		).toBeVisible();
	});

	it("paints each hunk action in the tone its meaning carries", () => {
		render(HunkView, { props: defaultProps() });

		expect(
			screen.getByRole("button", { name: "Comment Hunk" }).querySelector("svg"),
		).toHaveClass("text-accent");
		expect(
			screen.getByRole("button", { name: "Discard Hunk" }).querySelector("svg"),
		).toHaveClass("text-danger");
		expect(
			screen.getByRole("button", { name: "Stage Hunk" }).querySelector("svg"),
		).toHaveClass("text-success");
	});

	it("paints the unstage action in the warning tone", () => {
		render(HunkView, { props: defaultProps({ diffKind: "staged" }) });

		expect(
			screen.getByRole("button", { name: "Unstage Hunk" }).querySelector("svg"),
		).toHaveClass("text-warning");
	});

	// Staging takes the hunk out of the list, so the next hunk's button moves under
	// the pointer before a double click's second click arrives.
	it.each([
		["unstaged", "Stage Hunk", "onstagehunk"],
		["staged", "Unstage Hunk", "onunstagehunk"],
	] as const)(
		"acts once on a double click of %s's %s",
		async (diffKind, name, handler) => {
			const props = defaultProps({ diffKind });
			render(HunkView, { props });
			const button = screen.getByRole("button", { name });

			await fireEvent.click(button, { detail: 1 });
			await fireEvent.click(button, { detail: 2 });

			expect(props[handler]).toHaveBeenCalledTimes(1);
		},
	);

	it("offers whole-hunk and selected-line comment actions while review threads are hidden", async () => {
		const hidden = { reviewFilter: "none" as const };
		const view = render(HunkView, { props: defaultProps(hidden) });

		expect(
			screen.getByRole("button", { name: "Comment Hunk" }),
		).toBeInTheDocument();

		await view.rerender(
			defaultProps({
				...hidden,
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([0]),
				selectedCount: 1,
			}),
		);

		expect(
			screen.getByRole("button", { name: "Comment Lines (1)" }),
		).toBeInTheDocument();
	});

	it("reports the row a gutter press landed on after the reader scrolled to it", async () => {
		const onlinemousedown = vi.fn();
		const lines = contextLines(3000).map((line, index) =>
			index === 2500 ? { ...line, origin: "Add" as const } : line,
		);
		const { container } = render(HunkView, {
			props: defaultProps({
				fileDiffs: [fileOf("src/long.ts", lines)],
				onlinemousedown,
			}),
		});

		scrollTo(container, 2500 * 18);
		await tick();

		const grip = screen
			.getByText("line 2501")
			.closest(".diff-line")
			?.querySelector("[data-gutter-grip]") as HTMLElement;
		await fireEvent.mouseDown(grip);

		expect(onlinemousedown.mock.calls[0].slice(0, 3)).toEqual([
			"src/long.ts",
			0,
			2500,
		]);
	});

	it("reports the row build and the height build as named observations", async () => {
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

		render(HunkView, { props: defaultProps() });
		await flushPerf();
		disablePerf();

		const byName = new Map(observed.map((s) => [s.name, s.attrs]));
		expect(byName.get("diff.buildRows")).toEqual({ lines: 2 });
		expect(byName.get("diff.rowHeights")).toEqual({ rows: 3, wrap: "false" });
	});

	it("mounts a bounded number of rows for a hunk far larger than the viewport", () => {
		const { container } = render(HunkView, {
			props: defaultProps({
				fileDiffs: [fileOf("src/huge.ts", contextLines(5000))],
			}),
		});

		expect(container.querySelectorAll(".diff-line").length).toBeLessThan(200);
	});

	describe("threaded comment actions", () => {
		describeThreadedCommentActions(
			HunkView,
			defaultProps,
			".inline-comment-row",
			safeInvoke,
		);
	});
});

describe("HunkView gutter grip", () => {
	it("offers none on a line the diff does not select", () => {
		render(HunkView, { props: defaultProps({ selectsLine: changesOnly }) });

		const row = screen
			.getByText("context before")
			.closest(".diff-line") as HTMLElement;

		expect(within(row).queryByRole("button")).toBeNull();
	});

	it("offers one on a line the diff selects", () => {
		render(HunkView, { props: defaultProps() });

		const row = screen
			.getByText("context before")
			.closest(".diff-line") as HTMLElement;

		expect(row.querySelector("[data-gutter-grip]")).not.toBeNull();
	});

	it("names the line it selects", () => {
		render(HunkView, { props: defaultProps() });

		const grip = screen
			.getByText("added one")
			.closest(".diff-line")
			?.querySelector("[data-gutter-grip]");

		expect(grip).toHaveAccessibleName("Select added line 11");
	});
});

describe("HunkView thread marker", () => {
	const onAddedLine = (id: string) =>
		aThread({
			id,
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

	function markerOn(text: string): Element | null | undefined {
		return screen
			.getByText(text)
			.closest(".diff-line")
			?.querySelector(".thread-marker");
	}

	function markerCellOn(text: string): Element | null | undefined {
		return screen
			.getByText(text)
			.closest(".diff-line")
			?.querySelector(".thread-marker-cell");
	}

	it("holds a thread's card at the pane's left edge while the code pans", () => {
		const { container } = render(HunkView, {
			props: defaultProps({ viewComments: [onAddedLine("t1")] }),
		});

		const row = container.querySelector(
			".exact-virtual-rows .inline-comment-row",
		);

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it("counts the threads hanging on a line beside its numbers", () => {
		render(HunkView, {
			props: defaultProps({
				viewComments: [onAddedLine("t1"), onAddedLine("t2")],
			}),
		});

		expect(markerOn("added one")).toHaveTextContent("2");
		expect(markerOn("context before")).toBeNull();
	});

	it("draws the count in the most urgent state of the threads starting there", () => {
		render(HunkView, {
			props: defaultProps({
				viewComments: [
					{ ...onAddedLine("t1"), state: "done" },
					{ ...onAddedLine("t2"), state: "addressed" },
				],
			}),
		});

		expect(
			(markerOn("added one") as HTMLElement).style.getPropertyValue(
				"--thread-tone",
			),
		).toBe("var(--color-thread-addressed)");
	});

	it("keeps the empty column on a line no thread hangs on, so the code stays aligned", () => {
		render(HunkView, {
			props: defaultProps({
				viewComments: [onAddedLine("t1")],
			}),
		});

		expect(markerCellOn("context before")).not.toBeNull();
	});

	it("keeps the marker column while review threads are hidden and comments withheld", () => {
		render(HunkView, {
			props: defaultProps({
				viewComments: [onAddedLine("t1")],
				takesComments: false,
				reviewFilter: "none",
			}),
		});

		expect(markerCellOn("context before")).not.toBeNull();
	});

	it("reserves the marker column on a merge, where a whole-file thread can show", () => {
		const { container } = render(HunkView, {
			props: defaultProps({ isMerge: true }),
		});

		expect(container.querySelector(".thread-marker-cell")).not.toBeNull();
	});
});

describe("HunkView composer", () => {
	const card = createRawSnippet(() => ({
		render: () => "<p>the composer card</p>",
	}));

	it("holds the composer at the pane's left edge while the code pans", () => {
		render(HunkView, {
			props: defaultProps({
				composer: {
					place: {
						path: "src/main.ts",
						side: "New",
						startLine: 10,
						endLine: 10,
					},
					card,
				},
			}),
		});

		const row = screen
			.getByText("the composer card")
			.closest(".inline-composer-row");

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it("draws the composer under the line the comment ends on", () => {
		render(HunkView, {
			props: defaultProps({
				composer: {
					place: {
						path: "src/main.ts",
						side: "New",
						startLine: 10,
						endLine: 10,
					},
					card,
				},
			}),
		});

		const row = screen
			.getByText("the composer card")
			.closest(".inline-composer-row");
		const lines = [
			...document.querySelectorAll(".diff-line, .inline-composer-row"),
		]
			.filter((el) => !el.classList.contains("metrics-probe"))
			.map((el) => el.textContent?.trim());

		expect(row).not.toBeNull();
		expect(lines).toEqual([
			expect.stringContaining("context before"),
			"the composer card",
			expect.stringContaining("added one"),
		]);
	});

	it("scrolls a composer that opens below the viewport into view", async () => {
		const props = defaultProps({
			fileDiffs: [fileOf("src/long.ts", contextLines(3000))],
			selectedPath: "src/long.ts",
		});
		const view = render(HunkView, { props });

		await view.rerender({
			...props,
			composer: {
				place: {
					path: "src/long.ts",
					side: "New",
					startLine: 2500,
					endLine: 2500,
				},
				card,
			},
		});

		expect(screen.getByText("the composer card")).toBeInTheDocument();
	});

	it("leaves the reader where they scrolled when the open composer is rebuilt in place", async () => {
		const props = defaultProps({
			fileDiffs: [fileOf("src/long.ts", contextLines(3000))],
			selectedPath: "src/long.ts",
		});
		const place = {
			path: "src/long.ts",
			side: "New" as const,
			startLine: 2500,
			endLine: 2500,
		};
		const view = render(HunkView, { props });
		await view.rerender({ ...props, composer: { place, card } });
		scrollTo(view.container, 0);
		await tick();

		await view.rerender({ ...props, composer: { place: { ...place }, card } });

		expect(screen.queryByText("the composer card")).toBeNull();
	});
});

describe("HunkView selection comment", () => {
	it("leaves room under the last line for the action to hang into", () => {
		const { container } = render(HunkView, { props: defaultProps() });

		// The hunk header and two 18px lines, then the space.
		expect(
			container.querySelector<HTMLElement>(".exact-virtual-content")?.style
				.height,
		).toBe(`${FIXED_ROW_HEIGHTS.hunkHeader + 2 * 18 + CONTROL_SM_HEIGHT}px`);
	});

	function rowOf(text: string): HTMLElement {
		return screen.getByText(text).closest(".diff-line") as HTMLElement;
	}

	function selecting(lineIndices: number[]) {
		return {
			selectedHunkKey: "src/main.ts-0",
			selectedLineIndices: new Set(lineIndices),
			selectedCount: lineIndices.length,
		};
	}

	it("names the comment action with the selected line count at the end of the range", () => {
		render(HunkView, {
			props: defaultProps({
				...selecting([0, 1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: 2,
					history: null,
					held: false,
				},
			}),
		});

		const row = within(rowOf("added one"));
		expect(
			row.getByRole("button", { name: "Comment on 2 lines" }),
		).toBeVisible();
	});

	it("comments on the selection from the action", async () => {
		const oncommentselection = vi.fn();
		render(HunkView, {
			props: defaultProps({
				...selecting([1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: 1,
					history: null,
					held: false,
				},
				oncommentselection,
			}),
		});

		await fireEvent.click(
			screen.getByRole("button", { name: "Comment on 1 line" }),
		);

		expect(oncommentselection).toHaveBeenCalledTimes(1);
	});

	it("lists the selected lines' history from the action", async () => {
		const listed: string[] = [];
		render(HunkView, {
			props: defaultProps({
				...selecting([0, 1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: 2,
					history: () => listed.push("history"),
					held: false,
				},
			}),
		});

		await fireEvent.click(
			within(rowOf("added one")).getByRole("button", { name: "Line history" }),
		);

		expect(listed).toEqual(["history"]);
	});

	it("offers only the history where the selection takes no comment", () => {
		render(HunkView, {
			props: defaultProps({
				...selecting([0, 1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: null,
					history: () => {},
					held: false,
				},
			}),
		});

		const row = within(rowOf("added one"));
		expect(row.getByRole("button", { name: "Line history" })).toBeVisible();
		expect(row.queryByRole("button", { name: /^Comment on/ })).toBeNull();
	});

	it("says in its tooltip why the lines have no history yet", async () => {
		vi.useFakeTimers();
		onTestFinished(() => {
			document.querySelector(".tooltip-pop")?.remove();
			vi.useRealTimers();
		});
		render(HunkView, {
			props: defaultProps({
				...selecting([0, 1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: null,
					history: "uncommitted",
					held: false,
				},
			}),
		});

		await fireEvent.mouseEnter(
			within(rowOf("added one")).getByRole("button", { name: "Line history" }),
		);
		vi.advanceTimersByTime(SHOW_DELAY_MS);

		expect(document.querySelector(".tooltip-pop")).toHaveTextContent(
			"No history until these lines are committed",
		);
	});

	it("offers only the comment where the lines have no history to list", () => {
		render(HunkView, {
			props: defaultProps({
				...selecting([0, 1]),
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: 2,
					history: null,
					held: false,
				},
			}),
		});

		expect(
			within(rowOf("added one")).queryByRole("button", {
				name: "Line history",
			}),
		).toBeNull();
	});

	describe("with text selected in a line's code", () => {
		const followed: unknown[] = [];
		const charactersHistory: CharactersHistory =
			(file, line, side, range) => () =>
				followed.push({
					path: file.path,
					line: line.content,
					side,
					from: range.from,
					to: range.to,
				});

		beforeEach(() => {
			followed.splice(0);
		});

		afterEach(() => {
			document.getSelection()?.removeAllRanges();
		});

		async function selectIn(text: string, range: { from: number; to: number }) {
			selectText(
				rowOf(text).querySelector("[data-code-line]") as Element,
				range,
			);
			await nextSelectionChange();
			await tick();
		}

		function characterHistory(text: string): HTMLElement | null {
			return within(rowOf(text)).queryByRole("button", {
				name: "Character history",
			});
		}

		it("follows the selected characters from the action on their line", async () => {
			render(HunkView, { props: defaultProps({ charactersHistory }) });
			await selectIn("added one", { from: 6, to: 9 });

			await fireEvent.click(characterHistory("added one") as HTMLElement);

			expect(followed).toEqual([
				{ path: "src/main.ts", line: "added one", side: "new", from: 6, to: 9 },
			]);
		});

		it("follows a removed line's characters in the version before", async () => {
			const removal = fileOf("src/main.ts", [
				{
					origin: "Delete",
					content: "removed one",
					old_lineno: 4,
					new_lineno: null,
					spans: [],
				},
			]);
			render(HunkView, {
				props: defaultProps({ fileDiffs: [removal], charactersHistory }),
			});
			await selectIn("removed one", { from: 0, to: 7 });

			await fireEvent.click(characterHistory("removed one") as HTMLElement);

			expect(followed).toEqual([
				{
					path: "src/main.ts",
					line: "removed one",
					side: "old",
					from: 0,
					to: 7,
				},
			]);
		});

		it("offers it on the line the text is selected in alone", async () => {
			render(HunkView, { props: defaultProps({ charactersHistory }) });

			await selectIn("added one", { from: 6, to: 9 });

			expect(characterHistory("context before")).toBeNull();
		});

		it("keeps the text selected when the action is pressed", async () => {
			render(HunkView, { props: defaultProps({ charactersHistory }) });
			await selectIn("added one", { from: 6, to: 9 });

			const kept = await fireEvent.mouseDown(
				characterHistory("added one") as HTMLElement,
			);

			expect(kept).toBe(false);
		});

		it("keeps the text selected when the unavailable action is pressed", async () => {
			render(HunkView, {
				props: defaultProps({ charactersHistory: () => "uncommitted" }),
			});
			await selectIn("added one", { from: 6, to: 9 });

			const kept = await fireEvent.mouseDown(
				characterHistory("added one") as HTMLElement,
			);

			expect(kept).toBe(false);
		});

		it("says in its tooltip why the line has no history yet", async () => {
			render(HunkView, {
				props: defaultProps({ charactersHistory: () => "uncommitted" }),
			});
			await selectIn("added one", { from: 6, to: 9 });
			vi.useFakeTimers();
			onTestFinished(() => {
				document.querySelector(".tooltip-pop")?.remove();
				vi.useRealTimers();
			});

			await fireEvent.mouseEnter(characterHistory("added one") as HTMLElement);
			vi.advanceTimersByTime(SHOW_DELAY_MS);

			expect(document.querySelector(".tooltip-pop")).toHaveTextContent(
				"No history until this line is committed",
			);
		});

		it("offers it beside the actions of lines selected to the same line", async () => {
			render(HunkView, {
				props: defaultProps({
					...selecting([1]),
					selectionActions: {
						hunkKey: "src/main.ts-0",
						lineIndex: 1,
						commentCount: 1,
						history: () => {},
						held: false,
					},
					charactersHistory,
				}),
			});

			await selectIn("added one", { from: 6, to: 9 });

			const row = within(rowOf("added one"));
			expect(
				row.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
			expect(row.getByRole("button", { name: "Line history" })).toBeVisible();
			expect(
				row.getByRole("button", { name: "Character history" }),
			).toBeVisible();
		});

		it("offers none where no version holds the line", async () => {
			render(HunkView, {
				props: defaultProps({ charactersHistory: () => null }),
			});

			await selectIn("added one", { from: 6, to: 9 });

			expect(characterHistory("added one")).toBeNull();
		});

		it("withdraws it once the selection leaves the code", async () => {
			render(HunkView, { props: defaultProps({ charactersHistory }) });
			await selectIn("added one", { from: 6, to: 9 });

			document.getSelection()?.removeAllRanges();
			await nextSelectionChange();
			await tick();

			expect(characterHistory("added one")).toBeNull();
		});
	});

	it("draws no action where none is placed", () => {
		render(HunkView, { props: defaultProps(selecting([1])) });

		expect(
			screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ }),
		).toBeNull();
	});

	it("draws no comment control on a line", () => {
		render(HunkView, { props: defaultProps() });

		expect(
			screen.queryAllByRole("button", {
				name: /^Comment on (removed )?line/,
				hidden: true,
			}),
		).toEqual([]);
	});

	it("outlines a run of selected lines at its first and last line", () => {
		render(HunkView, { props: defaultProps(selecting([0, 1])) });

		expect(rowOf("context before")).toHaveClass(
			"in-selection",
			"selection-first",
		);
		expect(rowOf("added one")).toHaveClass("in-selection", "selection-last");
	});

	it("selects a context line from its line number where the diff selects it", () => {
		render(HunkView, { props: defaultProps() });

		expect(
			rowOf("context before").querySelector("[data-gutter-grip]"),
		).not.toBeNull();
	});

	it("draws no line number control on a line the diff does not select", () => {
		render(HunkView, { props: defaultProps({ selectsLine: changesOnly }) });

		expect(
			rowOf("context before").querySelector("[data-gutter-grip]"),
		).toBeNull();
	});
});

describe("HunkView line credit", () => {
	const SHOWN = "c0ffee0000000000000000000000000000000000";
	const SIDES: DiffSides = {
		before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
		after: { type: "commit", oid: SHOWN },
		afterIsLocalWork: false,
	};
	const CREDIT = /^Show where this line last changed\. Ana Lima/;
	const BEFORE = "Show the file before this change";
	const PARENT_FILE = {
		commit: "fade000000000000000000000000000000000000",
		path: "src/backoff.ts",
	};
	let authors: FakeLineAuthors;
	let credit: LineCredit;

	beforeEach(() => {
		authors = new FakeLineAuthors();
		authors.seed(11, aLineAuthor("Ana Lima"));
		credit = new LineCredit({
			authors,
			enabled: () => true,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
			capacity: 10,
			leaveListsOut: () => {},
		});
		drawTextAt([]);
	});
	afterEach(forgetTextBoxes);

	function rowOf(text: string): HTMLElement {
		return screen.getByText(text).closest(".diff-line") as HTMLElement;
	}

	it("credits the line the reader clicks on that line's row", async () => {
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		expect(
			await within(rowOf("added one")).findByRole("button", { name: CREDIT }),
		).toBeInTheDocument();
	});

	it("credits the line the pointer rests on", async () => {
		const scheduler = new FakeScheduler();
		render(HunkView, {
			props: defaultProps({ credit }),
			context: new Map([[SCHEDULER, scheduler]]),
		});

		await fireEvent.mouseMove(screen.getByText("added one"), { clientX: 1 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(
			await within(rowOf("added one")).findByRole("button", { name: CREDIT }),
		).toBeInTheDocument();
	});

	it("reads the clicked line in the commit the diff shows", async () => {
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		expect(authors.asked).toEqual([
			{
				side: { type: "commit", oid: SHOWN },
				path: "src/main.ts",
				lines: { first: 11, last: 11 },
				shownId: null,
				ignoreWhitespace: false,
			},
		]);
	});

	it("opens the commit its credit names", async () => {
		const opened: LineAuthor[] = [];
		render(HunkView, {
			props: defaultProps({
				credit,
				onopencredit: (author: LineAuthor) => opened.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.click(await screen.findByRole("button", { name: CREDIT }));

		expect(opened).toEqual([aLineAuthor("Ana Lima")]);
	});

	it("shows the file before the change its credit names", async () => {
		const edited = aLineAuthor("Ana Lima", PARENT_FILE);
		authors.seed(11, edited);
		const shown: LineAuthor[] = [];
		render(HunkView, {
			props: defaultProps({
				credit,
				onopenbefore: (author: LineAuthor) => shown.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.click(await screen.findByRole("button", { name: BEFORE }));

		expect(shown).toEqual([edited]);
	});

	it("names a change no commit holds yet as text with nothing to open", async () => {
		authors.seed(11, { commit: null, change: "staged" });
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		const label = await within(rowOf("added one")).findByText("Staged");
		expect(label.closest("button")).toBeNull();
	});

	it("says why where no line of the file can be credited", async () => {
		authors.refuse({ type: "commit", oid: SHOWN }, "tooLarge");
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		const label = await within(rowOf("added one")).findByText("File too large");
		expect(label.closest("button")).toBeNull();
	});

	it("offers nothing before a change that added the file", async () => {
		render(HunkView, {
			props: defaultProps({ credit, onopenbefore: () => {} }),
		});

		await fireEvent.click(screen.getByText("added one"));
		await screen.findByRole("button", { name: CREDIT });

		expect(screen.queryByRole("button", { name: BEFORE })).toBeNull();
	});

	it("leaves the credit to the toolbar where the code reaches under it", async () => {
		// The layout stub puts every box, the credit's included, at the top left.
		drawTextAt([{ left: 0, right: 900, top: 0, bottom: 16 }]);
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));
		await vi.waitFor(() => expect(credit.answer.status).toBe("ready"));

		expect(screen.queryByRole("button", { name: CREDIT })).toBeNull();
		expect(credit.drawnInRow).toBe(false);
	});

	it("says it draws the credit beside the line where the code leaves room", async () => {
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));
		await screen.findByRole("button", { name: CREDIT });

		expect(credit.drawnInRow).toBe(true);
	});

	it("draws the credit beside a short line though its break mark runs under it", async () => {
		drawTextAt((range) =>
			Array.from(document.querySelectorAll(".line-end")).some((mark) =>
				range.intersectsNode(mark),
			)
				? [{ left: 0, right: 900, top: 0, bottom: 16 }]
				: [],
		);
		render(HunkView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		expect(
			await screen.findByRole("button", { name: CREDIT }),
		).toBeInTheDocument();
	});

	describe("from the keyboard", () => {
		const CONTEXT_CREDIT = /^Show where this line last changed\. Bo Chen/;

		beforeEach(() => {
			authors.seed(10, aLineAuthor("Bo Chen"));
		});

		function code(): HTMLElement {
			return screen.getByRole("textbox", { name: "Code" });
		}

		it("credits the first line in view on Down", async () => {
			render(HunkView, { props: defaultProps({ credit }) });

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(
				await within(rowOf("context before")).findByRole("button", {
					name: CONTEXT_CREDIT,
				}),
			).toBeInTheDocument();
		});

		it("moves the credit to the next line on Down", async () => {
			render(HunkView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("context before"));

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(
				await within(rowOf("added one")).findByRole("button", { name: CREDIT }),
			).toBeInTheDocument();
		});

		it("moves the credit to the line above on Up", async () => {
			render(HunkView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("added one"));

			await fireEvent.keyDown(code(), { key: "ArrowUp" });

			expect(
				await within(rowOf("context before")).findByRole("button", {
					name: CONTEXT_CREDIT,
				}),
			).toBeInTheDocument();
		});

		it("keeps the credit on the first line when Up finds no line above", async () => {
			render(HunkView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("context before"));

			await fireEvent.keyDown(code(), { key: "ArrowUp" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 10 });
		});

		it("moves the credit up past the header between two hunks", async () => {
			const [above] = fileOf("src/main.ts", contextLines(2, 1)).hunks;
			const [below] = fileOf("src/main.ts", contextLines(2, 20)).hunks;
			const twoHunks = {
				...fileOf("src/main.ts", []),
				hunks: [above, { ...below, header: "@@ -20,2 +20,2 @@" }],
			};
			render(HunkView, {
				props: defaultProps({ credit, fileDiffs: [twoHunks] }),
			});
			await fireEvent.click(screen.getByText("line 20"));

			await fireEvent.keyDown(code(), { key: "ArrowUp" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 2 });
		});

		it("moves the credit onto a removed line in its old version", async () => {
			const change = fileOf("src/main.ts", [
				...contextLines(1, 10),
				{
					origin: "Delete",
					content: "removed one",
					old_lineno: 11,
					new_lineno: null,
					spans: [],
				},
			]);
			render(HunkView, {
				props: defaultProps({ credit, fileDiffs: [change] }),
			});
			await fireEvent.click(screen.getByText("line 10"));

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(credit.chosenLine).toMatchObject({ side: "old", number: 11 });
		});

		it("credits the first line in view of a scrolled diff on Down", async () => {
			const long = fileOf("src/main.ts", contextLines(3000));
			const view = render(HunkView, {
				props: defaultProps({ credit, fileDiffs: [long] }),
			});
			scrollTo(view.container, FIXED_ROW_HEIGHTS.hunkHeader + 999 * 18);
			await tick();

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 1000 });
		});

		it("scrolls the line the keys move to back into view", async () => {
			const long = fileOf("src/main.ts", contextLines(3000));
			const view = render(HunkView, {
				props: defaultProps({ credit, fileDiffs: [long] }),
			});
			await fireEvent.click(screen.getByText("line 1"));
			scrollTo(view.container, FIXED_ROW_HEIGHTS.hunkHeader + 2000 * 18);
			await tick();

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(await screen.findByText("line 2")).toBeInTheDocument();
		});

		it.each(["ArrowLeft", "ArrowRight"])(
			"leaves %s to the browser, which scrolls the code sideways",
			async (key) => {
				render(HunkView, { props: defaultProps({ credit }) });
				await fireEvent.click(screen.getByText("context before"));

				const scrolls = await fireEvent.keyDown(code(), { key });

				expect(scrolls).toBe(true);
			},
		);

		it("opens the commit that last changed the line on Enter", async () => {
			const opened: LineAuthor[] = [];
			render(HunkView, {
				props: defaultProps({
					credit,
					onopencredit: (author: LineAuthor) => opened.push(author),
				}),
			});
			await fireEvent.click(screen.getByText("added one"));
			await screen.findByRole("button", { name: CREDIT });

			await fireEvent.keyDown(code(), { key: "Enter" });

			expect(opened).toEqual([aLineAuthor("Ana Lima")]);
		});

		it("gives the code no stop in the Tab order while the credit is off", () => {
			const off = new LineCredit({
				authors,
				enabled: () => false,
				sides: () => SIDES,
				ignoreWhitespace: () => false,
				capacity: 10,
				leaveListsOut: () => {},
			});
			render(HunkView, { props: defaultProps({ credit: off }) });

			expect(screen.queryByRole("textbox", { name: "Code" })).toBeNull();
		});
	});

	it("leaves the row holding the selection's Comment action to that action", async () => {
		render(HunkView, {
			props: defaultProps({
				credit,
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 1,
					commentCount: 1,
					history: null,
					held: false,
				},
			}),
		});

		await fireEvent.click(screen.getByText("added one"));
		await vi.waitFor(() => expect(credit.answer.status).toBe("ready"));

		expect(screen.queryByRole("button", { name: CREDIT })).toBeNull();
	});
});
