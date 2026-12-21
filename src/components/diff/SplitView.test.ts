import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import {
	afterEach,
	assert,
	beforeEach,
	describe,
	expect,
	it,
	vi,
} from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub";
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
import { SCHEDULER } from "../../lib/scheduler.js";
import type { DiffSides } from "../../lib/shown-file.js";
import { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { DiffLine, FileDiff } from "../../lib/types.js";
import type { CharactersHistory } from "./SelectionActions.svelte";
import SplitView from "./SplitView.svelte";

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

// Two deletes facing one add: the pairing leaves the second delete opposite a
// phantom, which is the row shape both halves have to survive.
const lopsided = fileOf("src/main.ts", [
	{
		origin: "Context",
		content: "context before",
		old_lineno: 10,
		new_lineno: 10,
		spans: [],
	},
	{
		origin: "Delete",
		content: "removed one",
		old_lineno: 11,
		new_lineno: null,
		spans: [],
	},
	{
		origin: "Delete",
		content: "removed two",
		old_lineno: 12,
		new_lineno: null,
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

function defaultProps(overrides: Record<string, unknown> = {}) {
	return {
		...commentingLeaf,
		folds: new ThreadFolds(),
		contentMode: "hunk" as const,
		fileDiffs: [lopsided],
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
		selectionActions: null,
		oncommentselection: vi.fn(),
		credit: null,
		onopencredit: () => {},
		oncommenthunk: vi.fn(),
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

describe("SplitView", () => {
	it("pans back from the shorter side's own limit to reveal an earlier occurrence", async () => {
		const view = render(SplitView, {
			props: defaultProps({
				contentMode: "full",
				activeMatch: { row: 0, side: "old", start: 2, end: 5 },
			}),
		});
		const mark = screen.getByRole("mark");
		const viewport = mark.closest<HTMLElement>(".exact-virtual-viewport");
		const pan = mark.closest<HTMLElement>(".split-pan");
		assert(
			viewport && pan?.parentElement,
			"expected the mark in a split window",
		);
		setLayout(pan.parentElement, { left: 60, width: 380 });
		setLayout(pan, { left: -240, width: 680 });
		setLayout(mark, { left: -200, width: 24, height: 18 });
		viewport.scrollLeft = 2000;

		view.component.revealSearchRow(0);
		await tick();

		expect(viewport.scrollLeft).toBe(40);
		expect(
			mark
				.closest<HTMLElement>(".exact-virtual-rows")
				?.style.getPropertyValue("--pan-x"),
		).toBe("40px");
	});

	it("marks the exact occurrence across syntax and visible whitespace on its chosen side", async () => {
		const line: DiffLine = {
			...contextLines(1)[0],
			content: "fn\t  main",
			spans: [
				{ start: 0, end: 2, syntax_class: "syn-keyword", emphasized: false },
				{ start: 2, end: 9, syntax_class: "syn-function", emphasized: false },
			],
		};
		const props = defaultProps({
			contentMode: "full",
			fileDiffs: [fileOf("src/main.ts", [line])],
			showInvisibles: true,
		});
		const view = render(SplitView, { props });

		await view.rerender({
			...props,
			activeMatch: { row: 0, side: "new", start: 1, end: 6 },
		});

		expect(
			view.container.querySelector('[data-code-line="new"]')?.textContent,
		).toBe("fn→··main\t");
		const marks = view.container.querySelectorAll("[data-diff-match]");
		expect([...marks].map((mark) => mark.textContent).join("")).toBe("n→··m");
		expect(marks[0].closest("[data-code-line]")).toHaveAttribute(
			"data-code-line",
			"new",
		);
		const glyphs = Array.from(
			marks[0].querySelectorAll(".invisible-char"),
			(node) => node.textContent,
		);
		expect(glyphs.join("")).toBe("→··");
	});

	it("paints each hunk action in the tone its meaning carries", () => {
		render(SplitView, { props: defaultProps() });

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
		render(SplitView, { props: defaultProps({ diffKind: "staged" }) });

		expect(
			screen.getByRole("button", { name: "Unstage Hunk" }).querySelector("svg"),
		).toHaveClass("text-warning");
	});

	it("offers whole-hunk and selected-line comment actions while review threads are hidden", async () => {
		const hidden = { reviewFilter: "none" as const };
		const view = render(SplitView, { props: defaultProps(hidden) });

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

	it("mounts a bounded number of pair rows for a file far larger than the viewport", () => {
		const { container } = render(SplitView, {
			props: defaultProps({
				fileDiffs: [fileOf("src/huge.ts", contextLines(5000))],
			}),
		});

		const rows = container.querySelectorAll(".split-row");

		expect(rows.length).toBeGreaterThan(0);
		expect(rows.length).toBeLessThan(200);
	});

	it("renders both halves of every row, phantom included", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const cellCounts = Array.from(
			container.querySelectorAll(".split-row"),
			(row) => row.querySelectorAll(".split-cell").length,
		);

		expect(cellCounts).toEqual([2, 2, 2]);
	});

	it("tints the empty half of a phantom pair", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		expect(container.querySelectorAll(".split-phantom").length).toBe(1);
	});

	it("reports the row a gutter press landed on after the reader scrolled to it", async () => {
		const onlinemousedown = vi.fn();
		const lines = contextLines(3000).map((line, index) =>
			index === 2500
				? { ...line, origin: "Add" as const, old_lineno: null }
				: line,
		);
		const { container } = render(SplitView, {
			props: defaultProps({
				fileDiffs: [fileOf("src/long.ts", lines)],
				onlinemousedown,
			}),
		});

		scrollTo(container, 2500 * 18);
		await tick();

		const gutter = screen
			.getByText("line 2501")
			.closest(".split-cell")
			?.querySelector("[data-gutter-grip]") as HTMLElement;
		await fireEvent.mouseDown(gutter);

		expect(onlinemousedown.mock.calls[0].slice(0, 3)).toEqual([
			"src/long.ts",
			0,
			2500,
		]);
	});
});

describe("SplitView panning", () => {
	it("pins each pair row against the pan, one viewport wide", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const row = container.querySelector(".split-row");

		expect(row).toHaveStyle(
			`position: sticky; left: 0; width: ${window.innerWidth}px`,
		);
	});

	it("clamps each half's translation against that side's own ceiling", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const row = container.querySelector(".split-row") as HTMLElement;
		const half = window.innerWidth / 2;
		row.style.setProperty("--pan-x", "200px");
		row.style.setProperty("--max-l", `${half + 88}px`);
		row.style.setProperty("--max-r", `${half + 488}px`);

		const pans = Array.from(
			row.querySelectorAll(".split-pan"),
			(el) => getComputedStyle(el).transform,
		);

		expect(pans).toEqual(["translateX(-88px)", "translateX(-200px)"]);
	});

	it("translates inside the clipping window rather than translating the window", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const windows = [...container.querySelectorAll(".split-window")];

		expect(windows.length).toBeGreaterThan(0);
		for (const window of windows) {
			// Transforming the clipper moves its clip box too, which slides the
			// whole half out of the cell instead of panning the code within it.
			expect(getComputedStyle(window).transform).not.toContain("translateX");
			expect(window.querySelector(".split-pan")).not.toBeNull();
		}
	});

	it("publishes each side's full width, gutter and chrome included, as its ceiling", () => {
		// The layout stub gives the 100-character metrics probe a 900px box.
		const CHAR_WIDTH = 9;
		// "12" is the largest line number in the fixture, plus one.
		const GUTTER_CHARS = 3;
		// The thread-marker column, reserved whether or not a thread shows.
		const MARKER_CHARS = 3;
		// "context before", the widest content on either side.
		const WIDEST = 14;
		// One half's padding, accent border, gutter gap and divider.
		const CHROME = 28;
		const expected =
			(GUTTER_CHARS + MARKER_CHARS + WIDEST) * CHAR_WIDTH + CHROME;

		const { container } = render(SplitView, { props: defaultProps() });

		const style = container
			.querySelector(".split-view")
			?.getAttribute("style") as string;

		expect(style).toContain(`--max-l: ${expected}px`);
		expect(style).toContain(`--max-r: ${expected}px`);
		// The gutter sits outside the translated window, so a ceiling built from
		// text columns alone would stop short of the widest line's tail.
		expect(expected).toBeGreaterThan(WIDEST * CHAR_WIDTH + CHROME);
	});

	it("clips each half's window, so panned code cannot cross the pinned gutter", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const windows = [...container.querySelectorAll(".split-window")];

		expect(windows.length).toBeGreaterThan(0);
		for (const window of windows) {
			// The cell's own clip stops at the cell box, which the gutter sits
			// inside: without a clip on the window, content translated left paints
			// across the line numbers (doc-38 §4's "clipped window").
			expect(window).toHaveClass("overflow-clip");
		}
	});

	it("leaves the line-number gutters out of the translated window", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const gutters = Array.from(container.querySelectorAll(".split-gutter"));

		expect(gutters.length).toBeGreaterThan(0);
		for (const gutter of gutters) {
			expect(getComputedStyle(gutter).transform).not.toContain("translateX");
			expect(gutter.closest(".split-pan")).toBeNull();
		}
	});
});

describe("SplitView row shapes", () => {
	it("breaks a wrapped half mid-word, and leaves an unwrapped one alone", () => {
		const wrapped = render(SplitView, {
			props: defaultProps({ wordWrap: true }),
		});
		const unwrapped = render(SplitView, {
			props: defaultProps({ wordWrap: false }),
		});

		const contentOf = (root: Element) =>
			root.querySelector(".diff-line-content");

		expect(contentOf(wrapped.container)).toHaveClass(
			"break-all",
			"whitespace-pre-wrap",
		);
		expect(contentOf(unwrapped.container)).toHaveClass(
			"break-normal",
			"whitespace-pre",
		);
		expect(contentOf(unwrapped.container)).not.toHaveClass(
			"whitespace-pre-wrap",
		);
	});

	it("sizes the panned content to its text only when there is a pan", () => {
		const unwrapped = render(SplitView, {
			props: defaultProps({ wordWrap: false }),
		});
		const wrapped = render(SplitView, {
			props: defaultProps({ wordWrap: true }),
		});

		const panOf = (root: Element) => root.querySelector(".split-pan");

		expect(panOf(unwrapped.container)).toHaveClass("w-max");
		// A wrapped half has nothing to pan, and max-content there would let the
		// line run past the window instead of wrapping into the height
		// `rowHeights` predicted for it.
		expect(panOf(wrapped.container)).toHaveClass("w-full");
		expect(panOf(wrapped.container)).not.toHaveClass("w-max");
	});

	it("takes the hunk-header row's height from the declared token", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		const header = container.querySelector(".split-hunk-header") as Element;

		expect(getComputedStyle(header).height).toBe(
			`${FIXED_ROW_HEIGHTS.hunkHeader}px`,
		);
		expect(
			container.querySelector(".split-view")?.getAttribute("style"),
		).toContain("--diff-hunk-header-height:");
	});

	it("renders a comment row full width between its pair row and the next", () => {
		const { container } = render(SplitView, {
			props: defaultProps({
				viewComments: [
					aThread({
						id: "t1",
						review_id: "r1",
						text: "a note",
						anchor: {
							commit_oid: "oid",
							file_path: "src/main.ts",
							source: "FullFile",
							side: "New",
							start_line: 11,
							end_line: 11,
						},
					}),
				],
			}),
		});

		const rows = Array.from(
			container.querySelectorAll(
				".exact-virtual-rows :is(.split-row, .split-comment-row)",
			),
		);
		const commentIndex = rows.findIndex((row) =>
			row.classList.contains("split-comment-row"),
		);

		expect(commentIndex).toBeGreaterThan(0);
		expect(rows[commentIndex - 1].classList.contains("split-row")).toBe(true);
		expect(rows[commentIndex]).toHaveStyle(`width: ${window.innerWidth}px`);
	});

	it("renders a binary file's notice as one full-width row", () => {
		const { container } = render(SplitView, {
			props: defaultProps({
				selectedPath: null,
				fileDiffs: [
					{
						path: "assets/logo.png",
						status: "Modified" as const,
						is_binary: true,
						hunks: [],
					},
				],
			}),
		});

		const binary = container.querySelector(".binary-row");

		expect(binary?.textContent).toContain("Binary file");
		expect(binary).toHaveStyle(`width: ${window.innerWidth}px`);
		expect(container.querySelectorAll(".split-row").length).toBe(0);
	});
});

describe("threaded comment actions", () => {
	describeThreadedCommentActions(
		SplitView,
		defaultProps,
		".split-comment-row",
		safeInvoke,
	);
});

describe("SplitView gutter grip", () => {
	it("names the line it selects", () => {
		render(SplitView, { props: defaultProps() });

		const grip = screen
			.getByText("added one")
			.closest(".split-cell")
			?.querySelector("[data-gutter-grip]");

		expect(grip).toHaveAccessibleName("Select added line 11");
	});
});

describe("SplitView thread marker", () => {
	function threadOn(id: string, side: "Old" | "New", line: number) {
		return aThread({
			id,
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side,
				start_line: line,
				end_line: line,
			},
		});
	}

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

	it("counts each side's threads in that side's gutter", () => {
		render(SplitView, {
			props: defaultProps({
				viewComments: [
					threadOn("tNew", "New", 11),
					threadOn("tOld", "Old", 12),
				],
			}),
		});

		expect(markerOn("added one")).toHaveTextContent("1");
		expect(markerOn("removed two")).toHaveTextContent("1");
		expect(markerOn("removed one")).toBeNull();
	});

	it("keeps the empty column on a line no thread hangs on, so the code stays aligned", () => {
		render(SplitView, {
			props: defaultProps({
				viewComments: [threadOn("tNew", "New", 11)],
			}),
		});

		expect(markerCellOn("removed one")).not.toBeNull();
	});

	it("reserves the marker column on a merge, where a whole-file thread can show", () => {
		const { container } = render(SplitView, {
			props: defaultProps({ isMerge: true }),
		});

		expect(container.querySelector(".thread-marker-cell")).not.toBeNull();
	});
});

describe("SplitView selection comment", () => {
	it("leaves room under the last line for the action to hang into", () => {
		const { container } = render(SplitView, { props: defaultProps() });

		// The hunk header and three 18px rows, the second removed line
		// sharing none, then the space.
		expect(
			container.querySelector<HTMLElement>(".exact-virtual-content")?.style
				.height,
		).toBe(`${FIXED_ROW_HEIGHTS.hunkHeader + 3 * 18 + CONTROL_SM_HEIGHT}px`);
	});

	function cellsOf(text: string): HTMLElement[] {
		return screen
			.getAllByText(text)
			.map((el) => el.closest(".split-cell") as HTMLElement);
	}

	it("shows the selection scope beside the last selected row", () => {
		render(SplitView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([0, 3]),
				selectedCount: 2,
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 3,
					commentCount: 2,
					history: null,
					held: false,
				},
			}),
		});

		const row = cellsOf("added one")[0].closest<HTMLElement>(".split-row");
		assert(row);
		expect(
			within(row).getByRole("button", { name: "Comment on 2 lines" }),
		).toBeVisible();
	});

	it("lists the selected lines' history from the action", async () => {
		const listed: string[] = [];
		render(SplitView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([3]),
				selectedCount: 1,
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 3,
					commentCount: 1,
					history: () => listed.push("history"),
					held: false,
				},
			}),
		});

		await fireEvent.click(screen.getByRole("button", { name: "Line history" }));

		expect(listed).toEqual(["history"]);
	});

	it("offers no history where the selected lines have none to list", () => {
		render(SplitView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([3]),
				selectedCount: 1,
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 3,
					commentCount: 1,
					history: null,
					held: false,
				},
			}),
		});

		expect(screen.queryByRole("button", { name: "Line history" })).toBeNull();
	});

	it("comments on the selection from the action", async () => {
		const oncommentselection = vi.fn();
		render(SplitView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([3]),
				selectedCount: 1,
				selectionActions: {
					hunkKey: "src/main.ts-0",
					lineIndex: 3,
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

	describe("with text selected in a half's code", () => {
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

		async function selectIn(
			cell: HTMLElement,
			range: { from: number; to: number },
		) {
			selectText(cell.querySelector("[data-code-line]") as Element, range);
			await nextSelectionChange();
			await tick();
		}

		async function followCharacters() {
			await fireEvent.click(
				screen.getByRole("button", { name: "Character history" }),
			);
		}

		it("follows the characters selected in the version before", async () => {
			render(SplitView, { props: defaultProps({ charactersHistory }) });
			await selectIn(cellsOf("context before")[0], { from: 8, to: 14 });

			await followCharacters();

			expect(followed).toEqual([
				{
					path: "src/main.ts",
					line: "context before",
					side: "old",
					from: 8,
					to: 14,
				},
			]);
		});

		it("follows the characters selected in the version after", async () => {
			render(SplitView, { props: defaultProps({ charactersHistory }) });
			await selectIn(cellsOf("added one")[0], { from: 6, to: 9 });

			await followCharacters();

			expect(followed).toEqual([
				{ path: "src/main.ts", line: "added one", side: "new", from: 6, to: 9 },
			]);
		});

		it("offers it beside the actions of lines selected to the same row", async () => {
			render(SplitView, {
				props: defaultProps({
					selectedHunkKey: "src/main.ts-0",
					selectedLineIndices: new Set([3]),
					selectedCount: 1,
					selectionActions: {
						hunkKey: "src/main.ts-0",
						lineIndex: 3,
						commentCount: 1,
						history: () => {},
						held: false,
					},
					charactersHistory,
				}),
			});

			await selectIn(cellsOf("added one")[0], { from: 6, to: 9 });

			const row = within(
				cellsOf("added one")[0].closest(".split-row") as HTMLElement,
			);
			expect(
				row.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
			expect(row.getByRole("button", { name: "Line history" })).toBeVisible();
			expect(
				row.getByRole("button", { name: "Character history" }),
			).toBeVisible();
		});

		it("offers none where no version holds the line", async () => {
			render(SplitView, {
				props: defaultProps({ charactersHistory: () => null }),
			});

			await selectIn(cellsOf("added one")[0], { from: 6, to: 9 });

			expect(
				screen.queryByRole("button", { name: "Character history" }),
			).toBeNull();
		});
	});

	it("draws no comment control on a line", () => {
		render(SplitView, { props: defaultProps({ diffKind: "commit" }) });

		expect(
			screen.queryAllByRole("button", {
				name: /^Comment on (removed )?line/,
				hidden: true,
			}),
		).toEqual([]);
	});

	it("marks both sides of a selected context line", () => {
		render(SplitView, {
			props: defaultProps({
				selectedHunkKey: "src/main.ts-0",
				selectedLineIndices: new Set([0]),
				selectedCount: 1,
			}),
		});

		expect(
			cellsOf("context before").map((cell) =>
				cell.classList.contains("in-selection"),
			),
		).toEqual([true, true]);
	});

	it("selects a removed line from its line number", async () => {
		const onlinemousedown = vi.fn();
		render(SplitView, {
			props: defaultProps({ onlinemousedown, diffKind: "commit" }),
		});

		await fireEvent.mouseDown(
			screen
				.getByText("removed one")
				.closest(".split-cell")
				?.querySelector("[data-gutter-grip]") as HTMLElement,
		);

		expect(onlinemousedown).toHaveBeenCalledWith(
			"src/main.ts",
			0,
			1,
			expect.any(Array),
			expect.any(MouseEvent),
		);
	});

	it("draws no line number control on a line the diff does not select", () => {
		render(SplitView, {
			props: defaultProps({
				selectsLine: (line: DiffLine) => line.origin !== "Context",
			}),
		});

		expect(
			cellsOf("context before").map((cell) =>
				cell.querySelector("[data-gutter-grip]"),
			),
		).toEqual([null, null]);
	});
});

describe("SplitView line credit", () => {
	const PARENT = "decade0000000000000000000000000000000000";
	const SHOWN = "c0ffee0000000000000000000000000000000000";
	const SIDES: DiffSides = {
		before: { type: "commit", oid: PARENT },
		after: { type: "commit", oid: SHOWN },
	};
	const CREDIT = /^Show where this line last changed\. Ana Lima/;
	let authors: FakeLineAuthors;
	let credit: LineCredit;

	beforeEach(() => {
		authors = new FakeLineAuthors();
		authors.seed(10, aLineAuthor("Ana Lima"));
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

	function halfOf(text: string, side: "left" | "right"): HTMLElement {
		const [left, right] = screen
			.getAllByText(text)
			.map((node) => node.closest(".split-cell") as HTMLElement);
		return side === "left" ? left : right;
	}

	it("reads a line clicked in the old half with the lines the diff shows of the commit before the change", async () => {
		render(SplitView, { props: defaultProps({ credit }) });

		await fireEvent.click(
			within(halfOf("context before", "left")).getByText("context before"),
		);

		expect(authors.asked).toEqual([
			{
				side: { type: "commit", oid: PARENT },
				path: "src/main.ts",
				lines: { first: 10, last: 12 },
				shownId: null,
				ignoreWhitespace: false,
			},
		]);
	});

	it("credits the line in the half the reader clicked", async () => {
		render(SplitView, { props: defaultProps({ credit }) });

		await fireEvent.click(
			within(halfOf("context before", "right")).getByText("context before"),
		);

		expect(
			await within(halfOf("context before", "right")).findByRole("button", {
				name: CREDIT,
			}),
		).toBeInTheDocument();
		expect(
			within(halfOf("context before", "left")).queryByRole("button", {
				name: CREDIT,
			}),
		).toBeNull();
	});

	it("credits the line in the half the pointer rests on", async () => {
		const scheduler = new FakeScheduler();
		render(SplitView, {
			props: defaultProps({ credit }),
			context: new Map([[SCHEDULER, scheduler]]),
		});

		await fireEvent.mouseMove(
			within(halfOf("context before", "left")).getByText("context before"),
			{ clientX: 1 },
		);
		scheduler.advanceBy(POINTER_REST_MS);

		expect(
			await within(halfOf("context before", "left")).findByRole("button", {
				name: CREDIT,
			}),
		).toBeInTheDocument();
	});

	it.each(["left", "right"] as const)(
		"shows the file before the change its credit names in the %s half",
		async (side) => {
			const edited = aLineAuthor("Ana Lima", {
				commit: "fade000000000000000000000000000000000000",
				path: "src/backoff.ts",
			});
			authors.seed(10, edited);
			const shown: LineAuthor[] = [];
			render(SplitView, {
				props: defaultProps({
					credit,
					onopenbefore: (author: LineAuthor) => shown.push(author),
				}),
			});
			const half = halfOf("context before", side);
			await fireEvent.click(within(half).getByText("context before"));

			await fireEvent.click(
				await within(half).findByRole("button", {
					name: "Show the file before this change",
				}),
			);

			expect(shown).toEqual([edited]);
		},
	);

	describe("from the keyboard", () => {
		function code(): HTMLElement {
			return screen.getByRole("textbox", { name: "Code" });
		}

		async function clickHalf(text: string, side: "left" | "right") {
			await fireEvent.click(within(halfOf(text, side)).getByText(text));
		}

		it("credits the first line in view in the new half on Down", async () => {
			render(SplitView, { props: defaultProps({ credit }) });

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 10 });
		});

		it("moves the credit down its own half on Down", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await clickHalf("context before", "left");

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(credit.chosenLine).toMatchObject({ side: "old", number: 11 });
		});

		it("moves the credit up its own half on Up", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("added one"));

			await fireEvent.keyDown(code(), { key: "ArrowUp" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 10 });
		});

		it("keeps the credit where it is when its half has no line below", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("added one"));

			await fireEvent.keyDown(code(), { key: "ArrowDown" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 11 });
		});

		it("moves the credit to the old half of its row on Left", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("added one"));

			await fireEvent.keyDown(code(), { key: "ArrowLeft" });

			expect(credit.chosenLine).toMatchObject({ side: "old", number: 11 });
		});

		it("moves the credit to the new half of its row on Right", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await clickHalf("context before", "left");

			await fireEvent.keyDown(code(), { key: "ArrowRight" });

			expect(credit.chosenLine).toMatchObject({ side: "new", number: 10 });
		});

		it("keeps the credit where it is when the other half of its row is empty", async () => {
			render(SplitView, { props: defaultProps({ credit }) });
			await fireEvent.click(screen.getByText("removed two"));

			await fireEvent.keyDown(code(), { key: "ArrowRight" });

			expect(credit.chosenLine).toMatchObject({ side: "old", number: 12 });
		});

		it("credits the first line in view in the old half on Left", async () => {
			render(SplitView, { props: defaultProps({ credit }) });

			await fireEvent.keyDown(code(), { key: "ArrowLeft" });

			expect(credit.chosenLine).toMatchObject({ side: "old", number: 10 });
		});

		it("opens the commit that last changed the line on Enter", async () => {
			const opened: LineAuthor[] = [];
			render(SplitView, {
				props: defaultProps({
					credit,
					onopencredit: (author: LineAuthor) => opened.push(author),
				}),
			});
			await clickHalf("context before", "right");
			await within(halfOf("context before", "right")).findByRole("button", {
				name: CREDIT,
			});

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
			render(SplitView, { props: defaultProps({ credit: off }) });

			expect(screen.queryByRole("textbox", { name: "Code" })).toBeNull();
		});
	});
});

describe("SplitView composer", () => {
	const card = createRawSnippet(() => ({
		render: () => "<p>the composer card</p>",
	}));

	it("scrolls a composer that opens below the viewport into view", async () => {
		const props = defaultProps({
			fileDiffs: [fileOf("src/long.ts", contextLines(3000))],
			selectedPath: "src/long.ts",
		});
		const view = render(SplitView, { props });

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
});
