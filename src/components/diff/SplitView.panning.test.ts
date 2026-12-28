import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { assert, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { shownElement } from "../../__tests__/helpers/diff/shown-element.js";
import { showSideBySide } from "../../__tests__/helpers/diff/shown-hunks.js";
import {
	DIFF_ROWS,
	DIFF_VIEWPORT,
	INVISIBLE,
	LINE_CODE,
	LINE_NUMBER,
	SPLIT_ROW,
} from "../../__tests__/helpers/diff-parts.js";
import { setLayout } from "../../__tests__/helpers/layout-stub.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import SplitView from "./SplitView.svelte";

describe(SplitView, () => {
	describe("panning the code", () => {
		it("holds each row at the pane's left edge, one pane wide", () => {
			showSideBySide();

			expect(shownElement(SPLIT_ROW)).toHaveStyle(
				`position: sticky; left: 0; width: ${window.innerWidth}px`,
			);
		});

		it("stops each half at its own widest line", () => {
			showSideBySide();
			const row = shownElement(SPLIT_ROW);
			const half = window.innerWidth / 2;
			row.style.setProperty("--pan-x", "200px");
			row.style.setProperty("--max-l", `${half + 88}px`);
			row.style.setProperty("--max-r", `${half + 488}px`);

			const pans = Array.from(
				row.querySelectorAll("[data-split-pan]"),
				(pan) => getComputedStyle(pan).transform,
			);

			expect(pans).toEqual(["translateX(-88px)", "translateX(-200px)"]);
		});

		it("moves the code inside a window that clips it and stays put", () => {
			showSideBySide();

			const codeWindow = shownElement("[data-split-window]");

			expect(codeWindow).toHaveClass("overflow-clip");
			expect(getComputedStyle(codeWindow).transform).not.toContain(
				"translateX",
			);
			expect(codeWindow).toContainElement(shownElement("[data-split-pan]"));
		});

		it("leaves the line numbers where they are", () => {
			showSideBySide();

			const numbers = shownElement(LINE_NUMBER);

			expect(getComputedStyle(numbers).transform).not.toContain("translateX");
			expect(numbers.closest("[data-split-pan]")).toBeNull();
		});

		it("counts the numbers and margins of a half in how far it pans", () => {
			const charWidth = 9;
			const numbers = "12 ".length;
			const threadCounts = 3;
			const widestLine = "context before".length;
			const paddingAndBorders = 28;
			const full =
				(numbers + threadCounts + widestLine) * charWidth + paddingAndBorders;

			showSideBySide();

			const { style } = shownElement(".split-view");
			expect({
				old: style.getPropertyValue("--max-l"),
				new: style.getPropertyValue("--max-r"),
			}).toEqual({ old: `${full}px`, new: `${full}px` });
		});
	});

	describe("word wrap", () => {
		it("breaks a line mid-word when on", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: true }) });

			expect(shownElement(LINE_CODE)).toHaveClass(
				"break-all",
				"whitespace-pre-wrap",
			);
		});

		it("keeps a line whole when off", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: false }) });

			expect(shownElement(LINE_CODE)).toHaveClass(
				"break-normal",
				"whitespace-pre",
			);
		});

		it("keeps the code as wide as its window when on", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: true }) });

			expect(shownElement("[data-split-pan]")).toHaveClass("w-full");
			expect(shownElement("[data-split-pan]")).not.toHaveClass("w-max");
		});

		it("lets the code be as wide as its text when off", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: false }) });

			expect(shownElement("[data-split-pan]")).toHaveClass("w-max");
		});
	});

	describe("a search match", () => {
		it("pans back from the shorter half's own limit to an earlier one", async () => {
			const view = showSideBySide({
				contentMode: "full",
				activeMatch: { row: 0, side: "old", start: 2, end: 5 },
			});
			const mark = screen.getByRole("mark");
			const viewport = mark.closest<HTMLElement>(DIFF_VIEWPORT);
			const pan = mark.closest<HTMLElement>("[data-split-pan]");
			assert(viewport && pan?.parentElement);
			setLayout(pan.parentElement, { left: 60, width: 380 });
			setLayout(pan, { left: -240, width: 680 });
			setLayout(mark, { left: -200, width: 24, height: 18 });
			viewport.scrollLeft = 2000;

			view.component.nav.revealSearchRow(0, () => {});
			await tick();

			expect(viewport.scrollLeft).toBe(40);
			expect(shownElement(DIFF_ROWS).style.getPropertyValue("--pan-x")).toBe(
				"40px",
			);
		});

		it("is marked across syntax and visible whitespace, in its half alone", () => {
			const line = {
				...unchanged("fn\t  main", 1),
				spans: [
					{ start: 0, end: 2, syntax_class: "syn-keyword", emphasized: false },
					{ start: 2, end: 9, syntax_class: "syn-function", emphasized: false },
				],
			};

			showSideBySide({
				contentMode: "full",
				file: changedFile([hunkWith("@@ -1 +1 @@", [line])]),
				preferences: preferencesWith({ showInvisibles: true }),
				activeMatch: { row: 0, side: "new", start: 1, end: 6 },
			});

			const newHalf = shownElement('[data-code-line="new"]');
			expect(newHalf.textContent).toBe("fn\t  main\t");
			expect(textsOf(newHalf, "[data-diff-match]").join("")).toBe("n\t  m");
			expect(textsOf(newHalf, `[data-diff-match] ${INVISIBLE}`).join("")).toBe(
				"\t  ",
			);
			expect(
				textsOf(shownElement('[data-code-line="old"]'), "[data-diff-match]"),
			).toEqual([]);
		});
	});
});
