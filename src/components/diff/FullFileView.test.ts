import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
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
import { commentingDiff } from "../../__tests__/helpers/review-props.js";
import {
	nextSelectionChange,
	selectText,
} from "../../__tests__/helpers/selected-code.js";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import { aThread } from "../../__tests__/helpers/thread-fixture";
import { describeThreadedCommentActions } from "../../__tests__/helpers/threaded-comment-actions.js";
import { BlameColumn } from "../../lib/blame-column.svelte.js";
import type { DiffSides } from "../../lib/blame-target.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import { POINTER_REST_MS } from "../../lib/code-hover.js";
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
import { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type { DiffLine, FileDiff } from "../../lib/types.js";
import FullFileView from "./FullFileView.svelte";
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

// FullFileView renders the flat full-file line list and owns net-new contiguous
// click + shift-click selection state. It bubbles selected flat indices up via
// oncommentfullfile, and (via a rendered ThreadCard) reaches IPC for the
// threaded comment actions exercised below.

// A Modified file at a commit: context + add lines on the new side, plus one
// Delete line (new_lineno=null) that must NOT be a valid selection endpoint.
const modifiedFile: FileDiff = {
	path: "src/main.ts",
	old_path: null,
	status: "Modified",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [
		{
			header: "@@ -10,3 +10,4 @@",
			old_start: 10,
			old_lines: 3,
			new_start: 10,
			new_lines: 4,
			lines: [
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
				{
					origin: "Add",
					content: "added two",
					old_lineno: null,
					new_lineno: 12,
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
					origin: "Add",
					content: "added three",
					old_lineno: null,
					new_lineno: 13,
					spans: [],
				},
			],
		},
	],
};

const emptyFile: FileDiff = {
	path: "src/empty.ts",
	old_path: null,
	status: "Unknown",
	is_binary: false,
	old_size: null,
	new_size: null,
	old_id: null,
	new_id: null,
	hunks: [],
};

function defaultProps(overrides: Record<string, unknown> = {}) {
	return {
		...commentingDiff,
		folds: new ThreadFolds(),
		fileDiffs: [modifiedFile],
		showInvisibles: false,
		wordWrap: false,
		repoPath: "/repo",
		diffKind: "commit" as const,
		keysActive: true,
		oncommentfullfile: vi.fn(),
		credit: null,
		onopencredit: () => {},
		...overrides,
	};
}

function commentAction(): HTMLElement {
	return screen.getByRole("button", { name: /^Comment on \d+ lines?$/ });
}

function queryCommentAction(): HTMLElement | null {
	return screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ });
}

function selectedRows(): Element[] {
	return [...document.querySelectorAll(".diff-line.in-selection")];
}

function gutterGrip(text: string): HTMLElement {
	const grip = screen
		.getByText(text)
		.closest(".diff-line")
		?.querySelector("[data-gutter-grip]") as HTMLElement | null;
	if (!grip) throw new Error(`no gutter grip for "${text}"`);
	return grip;
}

describe("FullFileView", () => {
	it("V5: an empty/zero-hunk file renders no Comment affordance and never throws", () => {
		expect(() =>
			render(FullFileView, {
				props: defaultProps({ fileDiffs: [emptyFile] }),
			}),
		).not.toThrow();

		expect(screen.queryByRole("button", { name: /comment/i })).toBeNull();
	});

	it("numbers each line of a file shown whole once, since it holds no change", () => {
		const wholeFile: FileDiff = {
			...emptyFile,
			path: "src/whole.ts",
			hunks: [
				{
					header: "@@ -1,2 +1,2 @@",
					old_start: 1,
					old_lines: 2,
					new_start: 1,
					new_lines: 2,
					lines: [1, 2].map((n) => ({
						origin: "Context" as const,
						content: `line ${n}`,
						old_lineno: n,
						new_lineno: n,
						spans: [],
					})),
				},
			],
		};
		render(FullFileView, {
			props: defaultProps({
				diffKind: "current_file" as const,
				fileDiffs: [wholeFile],
			}),
		});

		const numbers = [
			...document.querySelectorAll(".diff-line[data-flat-index]"),
		].map((row) =>
			[...row.querySelectorAll(".gutter-num")].map((n) => n.textContent),
		);
		expect(numbers).toEqual([["1"], ["2"]]);
	});

	it("offers the Comment affordance in a current-file view, which the store now anchors by content", async () => {
		render(FullFileView, {
			props: defaultProps({ diffKind: "current_file" as const }),
		});

		await fireEvent.click(gutterGrip("added one"));
		await tick();

		expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
		expect(selectedRows()).toHaveLength(1);
	});

	it("offers the selected-line comment action while review threads are hidden", async () => {
		render(FullFileView, {
			props: defaultProps({ reviewFilter: "none" as const }),
		});

		await fireEvent.click(gutterGrip("added one"));
		await tick();

		expect(commentAction()).toBeTruthy();
		expect(selectedRows()).toHaveLength(1);
	});

	it("withholds the Comment action where the diff takes no comments", async () => {
		render(FullFileView, {
			props: defaultProps({ takesComments: false }),
		});

		await fireEvent.click(gutterGrip("added one"));
		await tick();

		expect(queryCommentAction()).toBeNull();
	});

	it("offers no Comment affordance in a staged view, which is not on the allowlist", async () => {
		render(FullFileView, {
			props: defaultProps({ diffKind: "staged" as const }),
		});

		await fireEvent.click(gutterGrip("added one"));
		await tick();

		expect(screen.queryByRole("button", { name: /comment/i })).toBeNull();
	});

	it("V6: a click sets a single-line selection and the affordance reports count 1", async () => {
		render(FullFileView, { props: defaultProps() });

		// No selection yet -> no affordance.
		expect(screen.queryByRole("button", { name: /comment/i })).toBeNull();

		await fireEvent.click(gutterGrip("added one"));
		await tick();

		expect(commentAction()).toBeTruthy();
		expect(selectedRows()).toHaveLength(1);
	});

	it("labels a shift-extended comment with its new-side line count", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, { props: defaultProps({ oncommentfullfile }) });

		await fireEvent.click(gutterGrip("added one")); // flat index 1
		await tick();
		// Shift-click "added three" (flat index 4); the contiguous span is 1..4.
		await fireEvent.click(gutterGrip("added three"), { shiftKey: true });
		await tick();

		const affordance = screen.getByRole("button", {
			name: "Comment on 3 lines",
		});
		await fireEvent.click(affordance);

		expect(oncommentfullfile).toHaveBeenCalledTimes(1);
		const [filePath, indices] = oncommentfullfile.mock.calls[0];
		expect(filePath).toBe("src/main.ts");
		// Indices are the flat line-list positions of the contiguous span (1..4).
		const sorted = Array.from(indices as Set<number>).sort((a, b) => a - b);
		expect(sorted).toEqual([1, 2, 3, 4]);
	});

	it("reports a shift-extended span for the comment being written", async () => {
		const onextendcomment = vi.fn();
		render(FullFileView, { props: defaultProps({ onextendcomment }) });

		await fireEvent.click(gutterGrip("added one"));
		await fireEvent.click(gutterGrip("added three"), { shiftKey: true });

		expect(onextendcomment).toHaveBeenCalledTimes(1);
		const [filePath, indices] = onextendcomment.mock.calls[0];
		expect(filePath).toBe("src/main.ts");
		expect([...(indices as Set<number>)].sort((a, b) => a - b)).toEqual([
			1, 2, 3, 4,
		]);
	});

	it("selects the span between the pressed row and the row the pointer reaches", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, {
			props: defaultProps({ oncommentfullfile }),
		});

		await fireEvent.mouseDown(gutterGrip("added one"));
		await tick();
		await fireEvent.mouseOver(screen.getByText("added three"), {
			buttons: 1,
		});
		await fireEvent.mouseUp(window);
		await fireEvent.click(commentAction());

		const indices = oncommentfullfile.mock.calls[0][1] as Set<number>;
		expect(Array.from(indices).sort((a, b) => a - b)).toEqual([1, 2, 3, 4]);
	});

	it("ends the drag when the pointer crosses a row with no button held", async () => {
		render(FullFileView, { props: defaultProps() });

		await fireEvent.mouseDown(gutterGrip("added one"));
		await fireEvent.mouseOver(screen.getByText("added three"), { buttons: 0 });
		await fireEvent.mouseOver(screen.getByText("added three"), { buttons: 1 });
		await tick();

		expect(commentAction()).toBeTruthy();
		expect(selectedRows()).toHaveLength(1);
	});

	it("stops a drag at the last new-side row before a removed line", async () => {
		render(FullFileView, { props: defaultProps() });

		await fireEvent.mouseDown(gutterGrip("added one"));
		await fireEvent.mouseOver(screen.getByText("removed one"), { buttons: 1 });
		await fireEvent.mouseUp(window);

		expect(commentAction()).toBeTruthy();
		expect(selectedRows()).toHaveLength(1);
	});

	it("stops extending the span once the button is released", async () => {
		render(FullFileView, { props: defaultProps() });

		await fireEvent.mouseDown(gutterGrip("added one"));
		await tick();
		await fireEvent.mouseUp(window);
		await fireEvent.mouseOver(screen.getByText("added three"), {
			buttons: 1,
		});
		await tick();

		expect(commentAction()).toBeTruthy();
		expect(selectedRows()).toHaveLength(1);
	});

	it("keeps the webview from starting its own text selection on a gutter press", async () => {
		render(FullFileView, { props: defaultProps() });

		const press = new MouseEvent("mousedown", {
			bubbles: true,
			cancelable: true,
		});
		gutterGrip("added one").dispatchEvent(press);

		expect(press.defaultPrevented).toBe(true);
	});

	it("names the line a gutter grip selects", () => {
		render(FullFileView, { props: defaultProps() });

		expect(gutterGrip("added one")).toHaveAccessibleName(
			"Select added line 11",
		);
	});

	it("a Delete line (new_lineno=null) is not selectable and not an endpoint", async () => {
		render(FullFileView, { props: defaultProps() });

		const deleteRow = screen
			.getByText("removed one")
			.closest(".diff-line") as HTMLElement;
		expect(within(deleteRow).queryByRole("button")).toBeNull();

		await fireEvent.click(deleteRow);
		await tick();

		expect(screen.queryByRole("button", { name: /comment/i })).toBeNull();
	});

	it("withholds jumps while the mounted conversation lacks a height", () => {
		stubLayout({ width: 900, height: 0, replace: true });
		const commented = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});
		const props = defaultProps({ viewComments: [commented] });
		const { container, component } = render(FullFileView, { props });

		expect(container.querySelector("[data-measured-row]")).toBeInTheDocument();
		expect(component.isReady()).toBe(false);
	});

	it("sizes the content from the column arithmetic plus the row chrome", () => {
		const { container } = render(FullFileView, { props: defaultProps() });

		// Three marker columns for the add control, three gutter columns for
		// line 13 plus one, twice, and 14 columns for "context before", at the
		// measured 9px per column, plus 35px of padding, border and gutter gaps.
		const content = container.querySelector(".exact-virtual-content");
		expect(content?.getAttribute("style")).toContain("width: 242px");
	});

	it("gives the content the pane's own width when rows wrap", () => {
		const { container } = render(FullFileView, {
			props: defaultProps({ wordWrap: true }),
		});

		const content = container.querySelector(".exact-virtual-content");
		expect(content?.getAttribute("style")).toContain("width: 100%");
	});

	it("renders rows unwrapped when the diff font is not fixed-pitch", () => {
		// measureRowMetrics compares a run of "i" against a run of "W"; different
		// widths mean the font advances per glyph, so column arithmetic — and with
		// it every wrapped row's height — stops being derivable.
		stubLayout({
			replace: true,
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") ? { width: 1200 } : undefined,
		});

		const { container } = render(FullFileView, {
			props: defaultProps({ wordWrap: true }),
		});

		const row = container.querySelector(".diff-line:not(.metrics-probe)");
		expect(row).toHaveClass("whitespace-pre");
		expect(row).not.toHaveClass("whitespace-pre-wrap");
	});

	it("breaks a wrapped row at the column limit rather than at a space", () => {
		const { container } = render(FullFileView, {
			props: defaultProps({ wordWrap: true }),
		});

		const row = container.querySelector(".diff-line:not(.metrics-probe)");

		expect(row).toHaveClass("whitespace-pre-wrap", "break-all");
	});

	it("leaves word breaking alone when rows do not wrap", () => {
		const { container } = render(FullFileView, { props: defaultProps() });

		const row = container.querySelector(".diff-line:not(.metrics-probe)");

		expect(row).toHaveClass("break-normal");
	});

	it("recomputes wrapped heights and holds the reader's place when the pane narrows", async () => {
		// jsdom's ResizeObserver is a no-op, so the pane never reports a new width.
		// This fake hands the test the callback the component registered.
		const resizes: (() => void)[] = [];
		vi.stubGlobal(
			"ResizeObserver",
			class {
				constructor(callback: () => void) {
					resizes.push(callback);
				}
				observe() {}
				unobserve() {}
				disconnect() {}
			},
		);
		stubLayout({ width: 900, height: 160, replace: true });
		const wide: FileDiff = {
			path: "src/wide.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,10 +1,10 @@",
					old_start: 1,
					old_lines: 10,
					new_start: 1,
					new_lines: 10,
					lines: Array.from({ length: 10 }, (_, index) => ({
						origin: "Context" as const,
						content: "x".repeat(174),
						old_lineno: index + 1,
						new_lineno: index + 1,
						spans: [],
					})),
				},
			],
		};

		const { container } = render(FullFileView, {
			props: defaultProps({
				fileDiffs: [wide],
				wordWrap: true,
				diffKind: "staged" as const,
			}),
		});
		const viewport = container.querySelector(
			".exact-virtual-viewport",
		) as HTMLElement;
		const content = container.querySelector(
			".exact-virtual-content",
		) as HTMLElement;

		// 9px per character over a 900px pane leaves 87 columns beside the marker
		// column, so 174 columns is two 18px lines; row 5 therefore starts at 180px.
		expect(content.getAttribute("style")).toContain(
			`height: ${360 + CONTROL_SM_HEIGHT}px`,
		);
		viewport.scrollTop = 185;
		viewport.dispatchEvent(new Event("scroll"));
		await tick();

		setLayout(container.querySelector(".list-area") as HTMLElement, {
			width: 450,
		});
		for (const resize of resizes) resize();
		await tick();
		await tick();

		// 37 columns now, so 174 columns is five lines and row 5 starts at 450px.
		expect(content.getAttribute("style")).toContain(
			`height: ${900 + CONTROL_SM_HEIGHT}px`,
		);
		expect(viewport.scrollTop).toBe(455);

		vi.unstubAllGlobals();
	});

	it("spans a selection across rows that were unmounted while scrolling", async () => {
		const oncommentfullfile = vi.fn();
		const lines = Array.from({ length: 3000 }, (_, index) => ({
			origin: "Context" as const,
			content: `line ${index}`,
			old_lineno: index + 1,
			new_lineno: index + 1,
			spans: [],
		}));
		const long: FileDiff = {
			path: "src/long.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,3000 +1,3000 @@",
					old_start: 1,
					old_lines: 3000,
					new_start: 1,
					new_lines: 3000,
					lines,
				},
			],
		};
		const { container } = render(FullFileView, {
			props: defaultProps({ fileDiffs: [long], oncommentfullfile }),
		});

		await fireEvent.click(gutterGrip("line 10"));
		await tick();

		const viewport = container.querySelector(
			".exact-virtual-viewport",
		) as HTMLElement;
		viewport.scrollTop = 2500 * 18;
		viewport.dispatchEvent(new Event("scroll"));
		await tick();
		expect(screen.queryAllByText("line 10").length).toBe(0);

		await fireEvent.click(gutterGrip("line 2500"), { shiftKey: true });
		await tick();
		await fireEvent.click(commentAction());

		const indices = oncommentfullfile.mock.calls[0][1] as Set<number>;
		expect(indices.size).toBe(2491);
		expect(indices.has(10) && indices.has(2500)).toBe(true);
	});

	it("drags a span across rows the list never mounted", async () => {
		const oncommentfullfile = vi.fn();
		const lines = Array.from({ length: 3000 }, (_, index) => ({
			origin: "Add" as const,
			content: `line ${index}`,
			old_lineno: null,
			new_lineno: index + 1,
			spans: [],
		}));
		const long: FileDiff = {
			path: "src/long.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,3000 +1,3000 @@",
					old_start: 1,
					old_lines: 3000,
					new_start: 1,
					new_lines: 3000,
					lines,
				},
			],
		};
		const { container } = render(FullFileView, {
			props: defaultProps({ fileDiffs: [long], oncommentfullfile }),
		});

		await fireEvent.mouseDown(gutterGrip("line 10"));
		await tick();

		const viewport = container.querySelector(
			".exact-virtual-viewport",
		) as HTMLElement;
		viewport.scrollTop = 2500 * 18;
		viewport.dispatchEvent(new Event("scroll"));
		await tick();
		expect(screen.queryAllByText("line 10").length).toBe(0);

		await fireEvent.mouseOver(screen.getByText("line 2500"), {
			buttons: 1,
		});
		await fireEvent.mouseUp(window);
		await fireEvent.click(commentAction());

		const indices = oncommentfullfile.mock.calls[0][1] as Set<number>;
		expect(indices.size).toBe(2491);
		expect(indices.has(10) && indices.has(2500)).toBe(true);
	});

	it("re-measures comment rows when the pane width changes", async () => {
		const resizes: (() => void)[] = [];
		vi.stubGlobal(
			"ResizeObserver",
			class {
				constructor(private readonly callback: ResizeObserverCallback) {}
				observe(target: Element) {
					resizes.push(() => {
						const box = {
							blockSize: target.getBoundingClientRect().height,
							inlineSize: target.getBoundingClientRect().width,
						};
						const rect = target.getBoundingClientRect();
						this.callback(
							[
								{
									target,
									borderBoxSize: [box],
									contentBoxSize: [box],
									devicePixelContentBoxSize: [box],
									contentRect: rect,
								},
							],
							this,
						);
					});
				}
				unobserve() {}
				disconnect() {}
			},
		);
		const commented = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});
		const { container } = render(FullFileView, {
			props: defaultProps({ viewComments: [commented] }),
		});
		const content = container.querySelector(
			".exact-virtual-content",
		) as HTMLElement;
		const before = content.getAttribute("style") ?? "";

		// A narrower pane reflows the card taller; the stale height would leave
		// the rows below it overlapping.
		for (const row of container.querySelectorAll("[data-measured-row]")) {
			setLayout(row, { height: 900 });
		}
		setLayout(container.querySelector(".list-area") as HTMLElement, {
			width: 450,
		});
		for (const resize of resizes) resize();
		await tick();

		expect(before).toContain(`height: ${490 + CONTROL_SM_HEIGHT}px`);
		expect(content.getAttribute("style")).toContain(
			`height: ${990 + CONTROL_SM_HEIGHT}px`,
		);

		vi.unstubAllGlobals();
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

		render(FullFileView, { props: defaultProps() });
		await flushPerf();
		disablePerf();

		const byName = new Map(observed.map((s) => [s.name, s.attrs]));
		expect(byName.get("diff.buildRows")).toEqual({ lines: 5 });
		expect(byName.get("diff.rowHeights")).toEqual({ rows: 5, wrap: "false" });
	});

	it("puts the Comment action on the selection's last line", async () => {
		render(FullFileView, { props: defaultProps() });
		await fireEvent.click(gutterGrip("added one"));

		await fireEvent.click(gutterGrip("added three"), { shiftKey: true });

		expect(
			screen.getByText("added three").closest(".diff-line"),
		).toContainElement(commentAction());
	});

	it("mounts a bounded number of rows for a file far larger than the viewport", () => {
		const lines = Array.from({ length: 5000 }, (_, index) => ({
			origin: "Context" as const,
			content: `line ${index}`,
			old_lineno: index + 1,
			new_lineno: index + 1,
			spans: [],
		}));
		const huge: FileDiff = {
			path: "src/huge.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,5000 +1,5000 @@",
					old_start: 1,
					old_lines: 5000,
					new_start: 1,
					new_lines: 5000,
					lines,
				},
			],
		};

		const { container } = render(FullFileView, {
			props: defaultProps({ fileDiffs: [huge] }),
		});

		expect(container.querySelectorAll(".diff-line").length).toBeLessThan(200);
	});

	function oneAddedLine(content: string, spans: DiffLine["spans"]): FileDiff {
		return {
			path: "src/ws.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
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
							spans,
						},
					],
				},
			],
		};
	}

	it("shows whitespace as glyph text, one glyph for each character", () => {
		const { container } = render(FullFileView, {
			props: defaultProps({
				fileDiffs: [oneAddedLine("\t x", [])],
				showInvisibles: true,
			}),
		});

		const invisible = container.querySelector(".invisible-char");

		expect(invisible?.textContent).toBe("→·");
	});

	it.each([
		{ highlighted: false, spans: [] },
		{
			highlighted: true,
			spans: [{ start: 0, end: 6, syntax_class: "", emphasized: false }],
		},
	])(
		"marks only the whitespace that ends a line before its break (highlighted: $highlighted)",
		({ spans }) => {
			const { container } = render(FullFileView, {
				props: defaultProps({
					fileDiffs: [oneAddedLine(" a b  \n", spans)],
					showInvisibles: true,
				}),
			});

			const trailing = container.querySelectorAll(".trailing-ws");

			expect([...trailing].map((mark) => mark.textContent)).toEqual(["··"]);
		},
	);

	describe("threaded comment actions", () => {
		describeThreadedCommentActions(
			FullFileView,
			defaultProps,
			".comment-row",
			safeInvoke,
		);
	});
});

describe("FullFileView thread marker", () => {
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

	it("counts the threads hanging on a line beside its numbers", () => {
		const onAddedLine = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

		render(FullFileView, {
			props: defaultProps({ viewComments: [onAddedLine] }),
		});

		expect(markerOn("added one")).toHaveTextContent("1");
		expect(markerOn("added two")).toBeNull();
	});

	it("holds a thread's card at the pane's left edge while the code pans", () => {
		const onAddedLine = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

		const { container } = render(FullFileView, {
			props: defaultProps({ viewComments: [onAddedLine] }),
		});

		const row = container.querySelector(".exact-virtual-rows .comment-row");

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it("keeps the empty column on a line no thread hangs on, so the code stays aligned", () => {
		const onAddedLine = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

		render(FullFileView, {
			props: defaultProps({ viewComments: [onAddedLine] }),
		});

		expect(markerCellOn("added two")).not.toBeNull();
	});

	it.each(["commit", "unstaged", "staged", "current_file"] as const)(
		"reserves the column on every line of a %s diff",
		(diffKind) => {
			const { container } = render(FullFileView, {
				props: defaultProps({ diffKind }),
			});

			expect(container.querySelectorAll(".thread-marker-cell")).toHaveLength(
				container.querySelectorAll(".diff-line:not(.metrics-probe)").length,
			);
		},
	);

	it("keeps the column on a staged thread while threads are hidden", () => {
		const onAddedLine = aThread({
			id: "t1",
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "FullFile",
				side: "New",
				start_line: 11,
				end_line: 11,
			},
		});

		render(FullFileView, {
			props: defaultProps({
				diffKind: "staged" as const,
				viewComments: [onAddedLine],
				reviewFilter: "none",
			}),
		});

		expect(markerCellOn("added one")).not.toBeNull();
	});
});

// The control shows only under the pointer, which jsdom cannot hover, so the
// queries look past the display rule that hides it at rest.
describe("FullFileView selection comment", () => {
	it("draws no comment control on a line", () => {
		render(FullFileView, { props: defaultProps() });

		expect(
			screen.queryAllByRole("button", {
				name: /^Comment on (removed )?line/,
				hidden: true,
			}),
		).toEqual([]);
	});

	it("comments on the selection when C is pressed", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, { props: defaultProps({ oncommentfullfile }) });
		await fireEvent.click(gutterGrip("added one"));

		await fireEvent.keyDown(window, { key: "c" });

		expect(oncommentfullfile).toHaveBeenCalledWith("src/main.ts", new Set([1]));
	});

	it("comments on nothing when C is pressed while its view is hidden", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, {
			props: defaultProps({ oncommentfullfile, keysActive: false }),
		});
		await fireEvent.click(gutterGrip("added one"));

		await fireEvent.keyDown(window, { key: "c" });

		expect(oncommentfullfile).not.toHaveBeenCalled();
	});

	it("comments on nothing when C is pressed without a selection", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, { props: defaultProps({ oncommentfullfile }) });

		await fireEvent.keyDown(window, { key: "c" });

		expect(oncommentfullfile).not.toHaveBeenCalled();
	});

	it("shows the action as soon as a press starts a range", async () => {
		render(FullFileView, { props: defaultProps() });

		await fireEvent.mouseDown(gutterGrip("added one"));

		expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
	});

	it("leaves C to the release while a press is still dragging a range", async () => {
		const oncommentfullfile = vi.fn();
		render(FullFileView, { props: defaultProps({ oncommentfullfile }) });
		await fireEvent.mouseDown(gutterGrip("added one"));

		await fireEvent.keyDown(window, { key: "c" });

		expect(oncommentfullfile).not.toHaveBeenCalled();
	});

	it("hides the action while a composer is open", async () => {
		const card = createRawSnippet(() => ({
			render: () => "<p>the composer card</p>",
		}));
		render(FullFileView, {
			props: defaultProps({
				composer: {
					place: {
						path: "src/main.ts",
						side: "New",
						startLine: 11,
						endLine: 11,
					},
					card,
				},
			}),
		});

		await fireEvent.click(gutterGrip("added one"));

		expect(queryCommentAction()).toBeNull();
	});
});

describe("FullFileView character history", () => {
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

	function rowOf(text: string): HTMLElement {
		return screen.getByText(text).closest(".diff-line") as HTMLElement;
	}

	async function selectIn(text: string, range: { from: number; to: number }) {
		selectText(rowOf(text).querySelector("[data-code-line]") as Element, range);
		await nextSelectionChange();
		await tick();
	}

	function characterHistory(text: string): HTMLElement | null {
		return within(rowOf(text)).queryByRole("button", {
			name: "Character history",
		});
	}

	it("follows the selected characters from the action on their line", async () => {
		render(FullFileView, { props: defaultProps({ charactersHistory }) });
		await selectIn("added one", { from: 6, to: 9 });

		await fireEvent.click(characterHistory("added one") as HTMLElement);

		expect(followed).toEqual([
			{ path: "src/main.ts", line: "added one", side: "new", from: 6, to: 9 },
		]);
	});

	it("follows a removed line's characters in the version before", async () => {
		render(FullFileView, { props: defaultProps({ charactersHistory }) });
		await selectIn("removed one", { from: 0, to: 7 });

		await fireEvent.click(characterHistory("removed one") as HTMLElement);

		expect(followed).toEqual([
			{ path: "src/main.ts", line: "removed one", side: "old", from: 0, to: 7 },
		]);
	});

	it("offers it on the line the text is selected in alone", async () => {
		render(FullFileView, { props: defaultProps({ charactersHistory }) });

		await selectIn("added one", { from: 6, to: 9 });

		expect(characterHistory("added two")).toBeNull();
	});

	it("offers it beside the actions of lines selected to the same line", async () => {
		render(FullFileView, { props: defaultProps({ charactersHistory }) });
		await fireEvent.click(gutterGrip("added one"));

		await selectIn("added one", { from: 6, to: 9 });

		const row = within(rowOf("added one"));
		expect(
			row.getByRole("button", { name: "Comment on 1 line" }),
		).toBeVisible();
		expect(
			row.getByRole("button", { name: "Character history" }),
		).toBeVisible();
	});

	it("offers it alone where no lines are selected", async () => {
		render(FullFileView, { props: defaultProps({ charactersHistory }) });

		await selectIn("added one", { from: 6, to: 9 });

		expect(queryCommentAction()).toBeNull();
	});

	it("offers none where no version holds the line", async () => {
		render(FullFileView, {
			props: defaultProps({ charactersHistory: () => null }),
		});

		await selectIn("added one", { from: 6, to: 9 });

		expect(characterHistory("added one")).toBeNull();
	});
});

describe("FullFileView composer", () => {
	const card = createRawSnippet(() => ({
		render: () => "<p>the composer card</p>",
	}));
	const longFile: FileDiff = {
		...modifiedFile,
		path: "src/long.ts",
		hunks: [
			{
				header: "@@ -1,3000 +1,3000 @@",
				old_start: 1,
				old_lines: 3000,
				new_start: 1,
				new_lines: 3000,
				lines: Array.from({ length: 3000 }, (_, index) => ({
					origin: "Context" as const,
					content: `line ${index + 1}`,
					old_lineno: index + 1,
					new_lineno: index + 1,
					spans: [],
				})),
			},
		],
	};

	it("holds the composer at the pane's left edge while the code pans", () => {
		render(FullFileView, {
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

		const row = screen.getByText("the composer card").closest(".composer-row");

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it("scrolls a composer that opens below the viewport into view", async () => {
		const props = defaultProps({ fileDiffs: [longFile] });
		const view = render(FullFileView, { props });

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

describe("FullFileView blame column", () => {
	const BEFORE = "decade0000000000000000000000000000000000";
	const AFTER = "c0ffee0000000000000000000000000000000000";
	const SIDES: DiffSides = {
		before: { type: "commit", oid: BEFORE },
		after: { type: "commit", oid: AFTER },
		afterIsLocalWork: false,
	};
	const ANA = {
		...aLineAuthor("Ana Lima"),
		commit: "a1a1000000000000000000000000000000000000",
	};
	const BO = {
		...aLineAuthor("Bo Chen"),
		commit: "b0b0000000000000000000000000000000000000",
	};
	const RUN = /^Show where these lines last changed\./;
	let blame: BlameColumn;

	beforeEach(async () => {
		const authors = new FakeLineAuthors();
		authors.seedAt(SIDES.before, 10, BO);
		authors.seedAt(SIDES.before, 11, ANA);
		authors.seedAt(SIDES.after, 10, BO);
		authors.seedAt(SIDES.after, 11, ANA);
		authors.seedAt(SIDES.after, 12, ANA);
		authors.seedAt(SIDES.after, 13, ANA);
		blame = new BlameColumn({
			authors,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
		});
		await blame.open(modifiedFile);
		drawTextAt([]);
	});
	afterEach(forgetTextBoxes);

	it("names who last changed a run once, at its first line", () => {
		render(FullFileView, { props: defaultProps({ blame }) });

		expect(screen.getAllByText("Bo Chen")).toHaveLength(1);
		expect(screen.getAllByText("Ana Lima")).toHaveLength(3);
	});

	it("shows the change a run names", async () => {
		const opened: LineAuthor[] = [];
		render(FullFileView, {
			props: defaultProps({
				blame,
				onopenchange: (author: LineAuthor) => opened.push(author),
			}),
		});

		const [first] = screen.getAllByRole("button", { name: RUN });
		await fireEvent.click(first);

		expect(opened).toEqual([BO]);
	});

	describe("in the unstaged diff", () => {
		const UNSTAGED_CHANGE = { commit: null, change: "unstaged" } as const;
		const UNSTAGED: DiffSides = {
			before: { type: "index" },
			after: { type: "workingTree" },
			afterIsLocalWork: false,
		};
		let unstaged: BlameColumn;

		beforeEach(async () => {
			const authors = new FakeLineAuthors();
			authors.seedAt(UNSTAGED.before, 10, BO);
			authors.seedAt(UNSTAGED.before, 11, ANA);
			authors.seedAt(UNSTAGED.after, 10, BO);
			for (const line of [11, 12, 13])
				authors.seedAt(UNSTAGED.after, line, UNSTAGED_CHANGE);
			unstaged = new BlameColumn({
				authors,
				sides: () => UNSTAGED,
				ignoreWhitespace: () => false,
			});
			await unstaged.open(modifiedFile);
		});

		it("names a run the unstaged change wrote by that change alone", () => {
			render(FullFileView, { props: defaultProps({ blame: unstaged }) });

			const [run] = screen.getAllByText("Unstaged");
			expect(run.parentElement).toHaveTextContent(/^Unstaged$/);
		});

		it("says why beside the runs of a side no line of which can be credited", async () => {
			const authors = new FakeLineAuthors();
			authors.seedAt(UNSTAGED.before, 10, BO);
			authors.seedAt(UNSTAGED.before, 11, ANA);
			authors.refuse(UNSTAGED.after, "filterDriver");
			const filtered = new BlameColumn({
				authors,
				sides: () => UNSTAGED,
				ignoreWhitespace: () => false,
			});
			await filtered.open(modifiedFile);
			render(FullFileView, { props: defaultProps({ blame: filtered }) });

			expect(screen.getAllByText("Filtered file")).toHaveLength(2);
		});

		it("offers nothing to open on a run no commit holds yet", () => {
			render(FullFileView, { props: defaultProps({ blame: unstaged }) });

			expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(2);
		});
	});

	it("marks each line whose credit passed over an ignored commit", async () => {
		const passedOver: LineAuthor = { ...ANA, credit: "passed_over_ignored" };
		const authors = new FakeLineAuthors();
		authors.seedAt(SIDES.before, 10, BO);
		authors.seedAt(SIDES.before, 11, passedOver);
		authors.seedAt(SIDES.after, 10, BO);
		authors.seedAt(SIDES.after, 11, passedOver);
		authors.seedAt(SIDES.after, 12, passedOver);
		authors.seedAt(SIDES.after, 13, passedOver);
		const skipping = new BlameColumn({
			authors,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
		});
		await skipping.open(modifiedFile);

		render(FullFileView, { props: defaultProps({ blame: skipping }) });

		expect(document.querySelectorAll(".lucide-eye-off")).toHaveLength(4);
	});

	it("draws no column once it closes", async () => {
		render(FullFileView, { props: defaultProps({ blame }) });

		blame.close();
		await tick();

		expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
	});
});

describe("FullFileView line credit", () => {
	const SIDES: DiffSides = {
		before: { type: "commit", oid: "decade0000000000000000000000000000000000" },
		after: { type: "commit", oid: "c0ffee0000000000000000000000000000000000" },
		afterIsLocalWork: false,
	};
	const ANA = /^Show where this line last changed\. Ana Lima/;
	const BO = /^Show where this line last changed\. Bo Chen/;
	let authors: FakeLineAuthors;
	let credit: LineCredit;

	beforeEach(() => {
		authors = new FakeLineAuthors();
		authors.seed(11, aLineAuthor("Ana Lima"));
		authors.seed(12, aLineAuthor("Bo Chen"));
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
		render(FullFileView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		expect(
			await within(rowOf("added one")).findByRole("button", { name: ANA }),
		).toBeInTheDocument();
	});

	it("shows the file before the change its credit names", async () => {
		const edited = aLineAuthor("Ana Lima", {
			commit: "fade000000000000000000000000000000000000",
			path: "src/backoff.ts",
		});
		authors.seed(11, edited);
		const shown: LineAuthor[] = [];
		render(FullFileView, {
			props: defaultProps({
				credit,
				onopenbefore: (author: LineAuthor) => shown.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.click(
			await within(rowOf("added one")).findByRole("button", {
				name: "Show the file before this change",
			}),
		);

		expect(shown).toEqual([edited]);
	});

	it("marks a credit that passed over an ignored commit", async () => {
		authors.seed(11, {
			...aLineAuthor("Ana Lima"),
			credit: "passed_over_ignored",
		});
		render(FullFileView, { props: defaultProps({ credit }) });

		await fireEvent.click(screen.getByText("added one"));

		await within(rowOf("added one")).findByRole("button", { name: ANA });
		expect(
			rowOf("added one").querySelector(".lucide-eye-off"),
		).toBeInTheDocument();
	});

	it("credits the line the pointer rests on", async () => {
		const scheduler = new FakeScheduler();
		render(FullFileView, {
			props: defaultProps({ credit }),
			context: new Map([[SCHEDULER, scheduler]]),
		});

		await fireEvent.mouseMove(screen.getByText("added one"), { clientX: 1 });
		scheduler.advanceBy(POINTER_REST_MS);

		expect(
			await within(rowOf("added one")).findByRole("button", { name: ANA }),
		).toBeInTheDocument();
	});

	it("moves the credit to the next line on Down", async () => {
		render(FullFileView, { props: defaultProps({ credit }) });
		await fireEvent.click(screen.getByText("added one"));

		await fireEvent.keyDown(screen.getByRole("textbox", { name: "Code" }), {
			key: "ArrowDown",
		});

		expect(
			await within(rowOf("added two")).findByRole("button", { name: BO }),
		).toBeInTheDocument();
	});

	it("opens the commit that last changed the line on Enter", async () => {
		const opened: LineAuthor[] = [];
		render(FullFileView, {
			props: defaultProps({
				credit,
				onopencredit: (author: LineAuthor) => opened.push(author),
			}),
		});
		await fireEvent.click(screen.getByText("added one"));
		await screen.findByRole("button", { name: ANA });

		await fireEvent.keyDown(screen.getByRole("textbox", { name: "Code" }), {
			key: "Enter",
		});

		expect(opened).toEqual([aLineAuthor("Ana Lima")]);
	});

	it("gives the code no stop in the Tab order while the credit is off", () => {
		const off = new LineCredit({
			authors: new FakeLineAuthors(),
			enabled: () => false,
			sides: () => SIDES,
			ignoreWhitespace: () => false,
			capacity: 10,
			leaveListsOut: () => {},
		});
		render(FullFileView, { props: defaultProps({ credit: off }) });

		expect(screen.queryByRole("textbox", { name: "Code" })).toBeNull();
	});
});
