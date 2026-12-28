import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	oneAddedLine,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { COMPOSER_ROW } from "../../__tests__/helpers/composer-parts.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { threadsWith } from "../../__tests__/helpers/diff/diff-threads.js";
import {
	contentStyle,
	fileViewport,
	firstLine,
	resizablePane,
} from "../../__tests__/helpers/diff/full-file-parts.js";
import { describeInlineThread } from "../../__tests__/helpers/diff/inline-thread-behavior.js";
import { numberedHunk } from "../../__tests__/helpers/diff/long-diff.js";
import {
	COMPOSER_TEXT,
	composerOn,
} from "../../__tests__/helpers/diff/open-composer.js";
import { showFullFile } from "../../__tests__/helpers/diff/shown-full-file.js";
import { markerColumnOn } from "../../__tests__/helpers/diff/thread-markers.js";
import {
	CHANGED_WORD,
	COMMENT_ROW,
	DIFF_LINE,
	DIFF_ROWS,
	INVISIBLE,
	LINE_NUMBER,
	TRAILING_SPACE,
} from "../../__tests__/helpers/diff-parts.js";
import { threadOn } from "../../__tests__/helpers/diff-row-fixture.js";
import { wideLetterW } from "../../__tests__/helpers/font-layout.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { measurementsOf } from "../../__tests__/helpers/measurements-of.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import { glyphsOver } from "../../__tests__/helpers/whitespace-glyphs.js";
import { CONTROL_SM_HEIGHT } from "../../lib/chrome-heights.js";
import FullFileView from "./FullFileView.svelte";

beforeEach(() => stubLayout({ width: 900, height: 400 }));

const threadOnAddedOne = threadOn("t1", "New", 11);

describe(FullFileView, () => {
	it("draws no line of a file with no changes", () => {
		showFullFile({ file: changedFile([]) });

		expect(document.querySelectorAll("[data-flat-index]")).toHaveLength(0);
	});

	it("numbers each line of a file shown whole once, since it holds no change", () => {
		showFullFile({
			diffKind: "current_file",
			file: changedFile([numberedHunk(1, 2)]),
		});

		const numbers = Array.from(
			document.querySelectorAll(`${DIFF_LINE}[data-flat-index]`),
		).map((row) => textsOf(row, LINE_NUMBER));
		expect(numbers).toEqual([["1"], ["2"]]);
	});

	it("mounts a bounded number of rows for a file far larger than the viewport", () => {
		showFullFile({
			file: changedFile([numberedHunk(1, 5000)]),
		});

		expect(document.querySelectorAll(DIFF_LINE).length).toBeLessThan(200);
	});

	it("measures what building the rows and their heights was about", async () => {
		const measurements = await measurementsOf(() => showFullFile());

		expect(measurements.get("diff.buildRows")).toEqual({ lines: 5 });
		expect(measurements.get("diff.rowHeights")).toEqual({
			rows: 5,
			wrap: "false",
		});
	});

	describeInlineThread((thread) =>
		showFullFile({ threads: threadsWith({ all: [thread] }) }),
	);

	describe("sizes", () => {
		it("withholds jumps while the mounted conversation lacks a height", () => {
			stubLayout({ width: 900, height: 0 });

			const { component } = showFullFile({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			});

			expect(component.nav.isReady()).toBe(false);
		});

		it("sizes the content from the column arithmetic plus the row chrome", () => {
			showFullFile();

			expect(contentStyle()).toContain("width: 242px");
		});

		it("gives the content the pane's own width when rows wrap", () => {
			showFullFile({
				preferences: preferencesWith({ wordWrap: true }),
			});

			expect(contentStyle()).toContain("width: 100%");
		});

		it("renders rows unwrapped when the diff font is not fixed-pitch", () => {
			stubLayout({
				width: 900,
				height: 400,
				measure: wideLetterW(1200),
			});

			showFullFile({
				preferences: preferencesWith({ wordWrap: true }),
			});

			expect(firstLine()).toHaveClass("whitespace-pre");
			expect(firstLine()).not.toHaveClass("whitespace-pre-wrap");
		});

		it("breaks a wrapped row at the column limit rather than at a space", () => {
			showFullFile({
				preferences: preferencesWith({ wordWrap: true }),
			});

			expect(firstLine()).toHaveClass("whitespace-pre-wrap", "break-all");
		});

		it("leaves word breaking alone when rows do not wrap", () => {
			showFullFile();

			expect(firstLine()).toHaveClass("break-normal");
		});

		it("recomputes wrapped heights and holds the reader's place when the pane narrows", async () => {
			const pane = resizablePane();
			stubLayout({ width: 900, height: 160 });
			const tenWideLines = changedFile([
				hunkWith(
					"@@ -1,10 +1,10 @@",
					Array.from({ length: 10 }, (_, index) =>
						unchanged("x".repeat(174), index + 1),
					),
				),
			]);
			showFullFile({
				file: tenWideLines,
				preferences: preferencesWith({ wordWrap: true }),
				diffKind: "staged",
			});
			fileViewport().scrollTop = 185;
			await fireEvent.scroll(fileViewport());

			await pane.narrowTo(450);

			expect(contentStyle()).toContain(`height: ${900 + CONTROL_SM_HEIGHT}px`);
			expect(fileViewport().scrollTop).toBe(455);
		});

		it("measures a thread again when the pane narrows", async () => {
			const pane = resizablePane();
			showFullFile({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			});

			await pane.narrowTo(450, 900);

			expect(contentStyle()).toContain(`height: ${990 + CONTROL_SM_HEIGHT}px`);
		});
	});

	describe("whitespace", () => {
		it("shows whitespace as glyph text, one glyph for each character", () => {
			showFullFile({
				file: oneAddedLine("\t x"),
				preferences: preferencesWith({ showInvisibles: true }),
			});

			expect(document.querySelector(INVISIBLE)).toHaveTextContent("→·");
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
				showFullFile({
					file: oneAddedLine(" a b  \n", spans),
					preferences: preferencesWith({ showInvisibles: true }),
				});

				expect(textsOf(document.body, TRAILING_SPACE)).toEqual(["··"]);
			},
		);

		it("shows what a changed blank is where its line changed in nothing else", () => {
			showFullFile({
				file: oneAddedLine("total\t \n", [
					{ start: 0, end: 5, syntax_class: "", emphasized: false },
					{ start: 5, end: 7, syntax_class: "", emphasized: true },
				]),
			});

			expect(textsOf(document.body, CHANGED_WORD)).toEqual(["\t "]);
			expect(glyphsOver(document.body)).toBe("→·");
		});

		it("draws nothing over a blank between two changed words", () => {
			showFullFile({
				file: oneAddedLine("net total\n", [
					{ start: 0, end: 3, syntax_class: "syn-type", emphasized: true },
					{ start: 3, end: 4, syntax_class: "", emphasized: true },
					{ start: 4, end: 9, syntax_class: "syn-variable", emphasized: true },
				]),
			});

			expect(textsOf(document.body, CHANGED_WORD)).toEqual([
				"net",
				" ",
				"total",
			]);
			expect(glyphsOver(document.body)).toBe("");
		});
	});

	describe("thread marker", () => {
		it("counts the threads hanging on a line beside its numbers", () => {
			showFullFile({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			});

			expect(markerColumnOn("added one")).toHaveTextContent("1");
		});

		it("keeps the column empty on a line no thread hangs on, so the code stays aligned", () => {
			showFullFile({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			});

			expect(markerColumnOn("added two")).toHaveTextContent(/^$/);
		});

		it("holds a thread's card at the pane's left edge while the code pans", () => {
			showFullFile({
				threads: threadsWith({ all: [threadOnAddedOne] }),
			});

			const row = document.querySelector(`${DIFF_ROWS} ${COMMENT_ROW}`);

			expect(row).toHaveStyle("position: sticky; left: 0");
		});

		it.each(["commit", "unstaged", "staged", "current_file"] as const)(
			"reserves the column on every line of a %s diff",
			(diffKind) => {
				showFullFile({ diffKind });

				expect(screen.getAllByTestId("marker-column")).toHaveLength(
					document.querySelectorAll(DIFF_LINE).length,
				);
			},
		);

		it("keeps the column on a staged thread while threads are hidden", () => {
			showFullFile({
				diffKind: "staged",
				threads: threadsWith({ all: [threadOnAddedOne], filter: "none" }),
			});

			expect(markerColumnOn("added one")).toBeInTheDocument();
		});
	});

	describe("composer", () => {
		it("holds the composer at the pane's left edge while the code pans", () => {
			showFullFile({
				composer: composerOn(10),
			});

			const row = screen.getByText(COMPOSER_TEXT).closest(COMPOSER_ROW);

			expect(row).toHaveStyle("position: sticky; left: 0");
		});

		it("scrolls a composer that opens below the viewport into view", async () => {
			const { rerender } = showFullFile({
				file: changedFile([numberedHunk(1, 3000)]),
			});

			await rerender({ composer: composerOn(2500) });

			expect(screen.getByText(COMPOSER_TEXT)).toBeInTheDocument();
		});
	});
});
