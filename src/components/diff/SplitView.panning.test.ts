import { screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { assert, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { setLayout } from "../../__tests__/helpers/layout-stub.js";
import { showSideBySide } from "../../__tests__/helpers/shown-hunks.js";
import { textsOf } from "../../__tests__/helpers/texts-of.js";
import SplitView from "./SplitView.svelte";

/** The first element of the shown diff that `selector` matches. */
function shown(selector: string): HTMLElement {
	const element = document.querySelector<HTMLElement>(selector);
	assert(element, `no ${selector} on screen`);
	return element;
}

describe(SplitView, () => {
	describe("panning the code", () => {
		it("holds each row at the pane's left edge, one pane wide", () => {
			showSideBySide();

			expect(shown(".split-row")).toHaveStyle(
				`position: sticky; left: 0; width: ${window.innerWidth}px`,
			);
		});

		it("stops each half at its own widest line", () => {
			showSideBySide();
			const row = shown(".split-row");
			const half = window.innerWidth / 2;
			row.style.setProperty("--pan-x", "200px");
			row.style.setProperty("--max-l", `${half + 88}px`);
			row.style.setProperty("--max-r", `${half + 488}px`);

			const pans = Array.from(
				row.querySelectorAll(".split-pan"),
				(pan) => getComputedStyle(pan).transform,
			);

			expect(pans).toEqual(["translateX(-88px)", "translateX(-200px)"]);
		});

		// Moving the clipped window would slide the whole half out of its cell, and
		// an unclipped one would paint the code across the line numbers.
		it("moves the code inside a window that clips it and stays put", () => {
			showSideBySide();

			const codeWindow = shown(".split-window");

			expect(codeWindow).toHaveClass("overflow-clip");
			expect(getComputedStyle(codeWindow).transform).not.toContain(
				"translateX",
			);
			expect(codeWindow).toContainElement(shown(".split-pan"));
		});

		it("leaves the line numbers where they are", () => {
			showSideBySide();

			const numbers = shown(".gutter-num");

			expect(getComputedStyle(numbers).transform).not.toContain("translateX");
			expect(numbers.closest(".split-pan")).toBeNull();
		});

		it("counts the numbers and margins of a half in how far it pans", () => {
			// The pane's stand-in gives the 100-character probe a 900px box.
			const charWidth = 9;
			const numbers = "12 ".length;
			const threadCounts = 3;
			const widestLine = "context before".length;
			const paddingAndBorders = 28;
			const full =
				(numbers + threadCounts + widestLine) * charWidth + paddingAndBorders;

			showSideBySide();

			const { style } = shown(".split-view");
			expect({
				old: style.getPropertyValue("--max-l"),
				new: style.getPropertyValue("--max-r"),
			}).toEqual({ old: `${full}px`, new: `${full}px` });
		});
	});

	describe("word wrap", () => {
		it("breaks a line mid-word when on", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: true }) });

			expect(shown(".diff-line-content")).toHaveClass(
				"break-all",
				"whitespace-pre-wrap",
			);
		});

		it("keeps a line whole when off", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: false }) });

			expect(shown(".diff-line-content")).toHaveClass(
				"break-normal",
				"whitespace-pre",
			);
		});

		// A wrapped half as wide as its text would run past the window rather than
		// wrap into the height its row was given.
		it("keeps the code as wide as its window when on", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: true }) });

			expect(shown(".split-pan")).toHaveClass("w-full");
			expect(shown(".split-pan")).not.toHaveClass("w-max");
		});

		it("lets the code be as wide as its text when off", () => {
			showSideBySide({ preferences: preferencesWith({ wordWrap: false }) });

			expect(shown(".split-pan")).toHaveClass("w-max");
		});
	});

	describe("a search match", () => {
		it("pans back from the shorter half's own limit to an earlier one", async () => {
			const view = showSideBySide({
				contentMode: "full",
				activeMatch: { row: 0, side: "old", start: 2, end: 5 },
			});
			const mark = screen.getByRole("mark");
			const viewport = mark.closest<HTMLElement>(".exact-virtual-viewport");
			const pan = mark.closest<HTMLElement>(".split-pan");
			assert(viewport && pan?.parentElement);
			setLayout(pan.parentElement, { left: 60, width: 380 });
			setLayout(pan, { left: -240, width: 680 });
			setLayout(mark, { left: -200, width: 24, height: 18 });
			viewport.scrollLeft = 2000;

			view.component.nav.revealSearchRow(0, () => {});
			await tick();

			expect(viewport.scrollLeft).toBe(40);
			expect(
				shown(".exact-virtual-rows").style.getPropertyValue("--pan-x"),
			).toBe("40px");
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
				fileDiffs: [changedFile([hunkWith("@@ -1 +1 @@", [line])])],
				preferences: preferencesWith({ showInvisibles: true }),
				activeMatch: { row: 0, side: "new", start: 1, end: 6 },
			});

			const newHalf = shown('[data-code-line="new"]');
			expect(newHalf.textContent).toBe("fn→··main\t");
			expect(textsOf(newHalf, "[data-diff-match]").join("")).toBe("n→··m");
			expect(
				textsOf(newHalf, "[data-diff-match] .invisible-char").join(""),
			).toBe("→··");
			expect(
				textsOf(shown('[data-code-line="old"]'), "[data-diff-match]"),
			).toEqual([]);
		});
	});
});
