import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { threadsWith } from "../../__tests__/helpers/diff-threads.js";
import { reportWidthOf } from "../../__tests__/helpers/fake-resize-observer.js";
import { fullFileProps } from "../../__tests__/helpers/full-file-props.js";
import { describeInlineThread } from "../../__tests__/helpers/inline-thread-behavior.js";
import {
	restoreLayout,
	setLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub";
import { numberedHunk } from "../../__tests__/helpers/long-diff.js";
import { measurementsOf } from "../../__tests__/helpers/measurements-of.js";
import {
	COMPOSER_TEXT,
	composerOn,
} from "../../__tests__/helpers/open-composer.js";
import { markerColumnOn } from "../../__tests__/helpers/thread-markers.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import type { DiffLine } from "../../lib/command-replies.js";
import FullFileView from "./FullFileView.svelte";

beforeEach(() => stubLayout({ width: 900, height: 400 }));
afterEach(restoreLayout);

const threadOnAddedOne = threadOn("t1", "New", 11);

function contentStyle(): string {
	const content = document.querySelector(".exact-virtual-content");
	return content?.getAttribute("style") ?? "";
}

function firstLine(): Element | null {
	return document.querySelector(".diff-line-content");
}

function lineArea(): HTMLElement {
	const area = document.querySelector<HTMLElement>(".list-area");
	if (!area) throw new Error("the file is not on screen");
	return area;
}

function viewport(): Element {
	const scroller = document.querySelector(".exact-virtual-viewport");
	if (!scroller) throw new Error("the file is not on screen");
	return scroller;
}

/** Has the pane and each thread in it report their sizes, the pane first 900px
 *  wide and then what the test sets. */
function resizablePane() {
	const pane = reportWidthOf(
		(target) => target.matches(".list-area, [data-measured-row]"),
		900,
	);

	return {
		async narrowTo(width: number, threadHeight = 0): Promise<void> {
			setLayout(lineArea(), { width });
			pane.resize(width, threadHeight);
			await tick();
			await tick();
		},
	};
}

describe("FullFileView", () => {
	it("draws no line of a file with no changes", () => {
		render(FullFileView, {
			props: fullFileProps({ fileDiffs: [changedFile([])] }),
			context: clockContext(),
		});

		expect(document.querySelectorAll("[data-flat-index]")).toHaveLength(0);
	});

	it("numbers each line of a file shown whole once, since it holds no change", () => {
		render(FullFileView, {
			props: fullFileProps({
				diffKind: "current_file",
				fileDiffs: [changedFile([numberedHunk(1, 2)])],
			}),
			context: clockContext(),
		});

		const numbers = Array.from(
			document.querySelectorAll(".diff-line[data-flat-index]"),
		).map((row) =>
			Array.from(row.querySelectorAll(".gutter-num")).map((n) => n.textContent),
		);
		expect(numbers).toEqual([["1"], ["2"]]);
	});

	it("mounts a bounded number of rows for a file far larger than the viewport", () => {
		render(FullFileView, {
			props: fullFileProps({
				fileDiffs: [changedFile([numberedHunk(1, 5000)])],
			}),
			context: clockContext(),
		});

		expect(document.querySelectorAll(".diff-line").length).toBeLessThan(200);
	});

	it("measures what building the rows and their heights was about", async () => {
		const measurements = await measurementsOf(() =>
			render(FullFileView, { props: fullFileProps(), context: clockContext() }),
		);

		expect(measurements.get("diff.buildRows")).toEqual({ lines: 5 });
		expect(measurements.get("diff.rowHeights")).toEqual({
			rows: 5,
			wrap: "false",
		});
	});

	describeInlineThread((thread) =>
		render(FullFileView, {
			props: fullFileProps({ threads: threadsWith({ all: [thread] }) }),
			context: clockContext(),
		}),
	);
});

describe("FullFileView sizes", () => {
	it("withholds jumps while the mounted conversation lacks a height", () => {
		stubLayout({ width: 900, height: 0, replace: true });

		const { component } = render(FullFileView, {
			props: fullFileProps({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			}),
			context: clockContext(),
		});

		expect(component.nav.isReady()).toBe(false);
	});

	it("sizes the content from the column arithmetic plus the row chrome", () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		// Three marker columns for the add control, three gutter columns for
		// line 13 plus one, twice, and 14 columns for "context before", at the
		// measured 9px per column, plus 35px of padding, border and gutter gaps.
		expect(contentStyle()).toContain("width: 242px");
	});

	it("gives the content the pane's own width when rows wrap", () => {
		render(FullFileView, {
			props: fullFileProps({
				preferences: preferencesWith({ wordWrap: true }),
			}),
			context: clockContext(),
		});

		expect(contentStyle()).toContain("width: 100%");
	});

	it("renders rows unwrapped when the diff font is not fixed-pitch", () => {
		// A run of "W" wider than a run of "i" means the font advances per glyph,
		// so no wrapped row's height follows from its columns.
		stubLayout({
			replace: true,
			width: 900,
			height: 400,
			measure: (el) =>
				el.textContent?.startsWith("W") ? { width: 1200 } : undefined,
		});

		render(FullFileView, {
			props: fullFileProps({
				preferences: preferencesWith({ wordWrap: true }),
			}),
			context: clockContext(),
		});

		expect(firstLine()).toHaveClass("whitespace-pre");
		expect(firstLine()).not.toHaveClass("whitespace-pre-wrap");
	});

	it("breaks a wrapped row at the column limit rather than at a space", () => {
		render(FullFileView, {
			props: fullFileProps({
				preferences: preferencesWith({ wordWrap: true }),
			}),
			context: clockContext(),
		});

		expect(firstLine()).toHaveClass("whitespace-pre-wrap", "break-all");
	});

	it("leaves word breaking alone when rows do not wrap", () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		expect(firstLine()).toHaveClass("break-normal");
	});

	it("recomputes wrapped heights and holds the reader's place when the pane narrows", async () => {
		const pane = resizablePane();
		stubLayout({ width: 900, height: 160, replace: true });
		const tenWideLines = changedFile([
			hunkWith(
				"@@ -1,10 +1,10 @@",
				Array.from({ length: 10 }, (_, index) =>
					unchanged("x".repeat(174), index + 1),
				),
			),
		]);
		render(FullFileView, {
			props: fullFileProps({
				fileDiffs: [tenWideLines],
				preferences: preferencesWith({ wordWrap: true }),
				diffKind: "staged",
			}),
			context: clockContext(),
		});
		// 9px per character over a 900px pane leaves 87 columns beside the marker
		// column, so 174 columns is two 18px lines and row 5 starts at 180px.
		viewport().scrollTop = 185;
		await fireEvent.scroll(viewport());

		await pane.narrowTo(450);

		// 37 columns now, so 174 columns is five lines and row 5 starts at 450px.
		expect(contentStyle()).toContain(`height: ${900 + CONTROL_SM_HEIGHT}px`);
		expect(viewport().scrollTop).toBe(455);
	});

	it("measures a thread again when the pane narrows", async () => {
		const pane = resizablePane();
		render(FullFileView, {
			props: fullFileProps({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			}),
			context: clockContext(),
		});

		await pane.narrowTo(450, 900);

		expect(contentStyle()).toContain(`height: ${990 + CONTROL_SM_HEIGHT}px`);
	});
});

describe("FullFileView whitespace", () => {
	function oneAddedLine(content: string, spans: DiffLine["spans"] = []) {
		return changedFile([
			hunkWith("@@ -1,0 +1,1 @@", [{ ...added(content, 1), spans }]),
		]);
	}

	it("shows whitespace as glyph text, one glyph for each character", () => {
		render(FullFileView, {
			props: fullFileProps({
				fileDiffs: [oneAddedLine("\t x")],
				preferences: preferencesWith({ showInvisibles: true }),
			}),
			context: clockContext(),
		});

		expect(document.querySelector(".invisible-char")).toHaveTextContent("→·");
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
			render(FullFileView, {
				props: fullFileProps({
					fileDiffs: [oneAddedLine(" a b  \n", spans)],
					preferences: preferencesWith({ showInvisibles: true }),
				}),
				context: clockContext(),
			});

			const trailing = Array.from(document.querySelectorAll(".trailing-ws"));

			expect(trailing.map((mark) => mark.textContent)).toEqual(["··"]);
		},
	);
});

describe("FullFileView thread marker", () => {
	it("counts the threads hanging on a line beside its numbers", () => {
		render(FullFileView, {
			props: fullFileProps({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			}),
			context: clockContext(),
		});

		expect(markerColumnOn("added one")).toHaveTextContent("1");
	});

	it("keeps the column empty on a line no thread hangs on, so the code stays aligned", () => {
		render(FullFileView, {
			props: fullFileProps({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			}),
			context: clockContext(),
		});

		expect(markerColumnOn("added two")).toHaveTextContent(/^$/);
	});

	it("holds a thread's card at the pane's left edge while the code pans", () => {
		render(FullFileView, {
			props: fullFileProps({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			}),
			context: clockContext(),
		});

		const row = document.querySelector(".exact-virtual-rows .comment-row");

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it.each(["commit", "unstaged", "staged", "current_file"] as const)(
		"reserves the column on every line of a %s diff",
		(diffKind) => {
			render(FullFileView, {
				props: fullFileProps({ diffKind }),
				context: clockContext(),
			});

			expect(document.querySelectorAll(".thread-marker-cell")).toHaveLength(
				document.querySelectorAll(".diff-line:not(.metrics-probe)").length,
			);
		},
	);

	it("keeps the column on a staged thread while threads are hidden", () => {
		render(FullFileView, {
			props: fullFileProps({
				diffKind: "staged",
				threads: threadsWith({ all: [threadOnAddedOne], filter: "none" }),
			}),
			context: clockContext(),
		});

		expect(markerColumnOn("added one")).toBeInTheDocument();
	});
});

describe("FullFileView composer", () => {
	it("holds the composer at the pane's left edge while the code pans", () => {
		render(FullFileView, {
			props: fullFileProps({
				composer: composerOn(10),
			}),
			context: clockContext(),
		});

		const row = screen.getByText(COMPOSER_TEXT).closest(".composer-row");

		expect(row).toHaveStyle("position: sticky; left: 0");
	});

	it("scrolls a composer that opens below the viewport into view", async () => {
		const props = fullFileProps({
			fileDiffs: [changedFile([numberedHunk(1, 3000)])],
		});
		const view = render(FullFileView, { props, context: clockContext() });

		await view.rerender({
			...props,
			composer: composerOn(2500),
		});

		expect(screen.getByText(COMPOSER_TEXT)).toBeInTheDocument();
	});
});
