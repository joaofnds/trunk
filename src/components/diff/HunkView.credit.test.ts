import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import {
	CreditedCode,
	clickCode,
	creditTo,
	pressInCode,
} from "../../__tests__/helpers/credited-code.js";
import { COMMIT_SIDES } from "../../__tests__/helpers/credited-reader.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { numberedHunk } from "../../__tests__/helpers/long-diff.js";
import {
	scrollRowsTo,
	selecting,
	showInline,
} from "../../__tests__/helpers/shown-hunks.js";
import { drawTextAt } from "../../__tests__/helpers/text-layout.js";
import { FIXED_ROW_HEIGHTS } from "../../lib/diff/diff-row-heights.js";
import HunkView from "./HunkView.svelte";

const oneAdded = changedFile([
	hunkWith("@@ -10 +10,2 @@", [
		unchanged("context before", 10),
		added("added one", 11),
	]),
]);
const long = changedFile([numberedHunk(1, 3000)]);

/** The scroll offset that puts `line` of `long` at the top of the pane. */
function topOf(line: number): number {
	return FIXED_ROW_HEIGHTS.hunkHeader + (line - 1) * 18;
}

describe(HunkView, () => {
	describe("the credit of the reader's line", () => {
		let code: CreditedCode;

		beforeEach(() => {
			code = CreditedCode.untilTestEnds();
			code.authors.seed(11, aLineAuthor("Ana Lima"));
		});

		it("reads every line the diff shows of its commit at once", async () => {
			showInline({ authors: code.shown, fileDiffs: [oneAdded] });

			await clickCode(screen.getByText("added one"));

			expect(code.authors.asked).toEqual([
				{
					side: COMMIT_SIDES.after,
					path: "src/main.ts",
					lines: { first: 10, last: 11 },
					shownId: null,
					ignoreWhitespace: false,
				},
			]);
		});

		it("names a change no commit holds yet, with nothing to open", async () => {
			code.authors.seed(11, { commit: null, change: "staged" });
			showInline({ authors: code.shown });

			await clickCode(screen.getByText("added one"));

			expect(screen.getByText("Staged").closest("button")).toBeNull();
		});

		it("says why where no line of the file can be credited", async () => {
			code.authors.refuse(COMMIT_SIDES.after, "tooLarge");
			showInline({ authors: code.shown });

			await clickCode(screen.getByText("added one"));

			expect(screen.getByText("File too large").closest("button")).toBeNull();
		});

		it("is left out where the code reaches under it", async () => {
			// The pane's stand-in puts every box, the credit's included, at the top left.
			drawTextAt([{ left: 0, right: 900, top: 0, bottom: 16 }]);
			showInline({ authors: code.shown });

			await clickCode(screen.getByText("added one"));

			expect(creditTo("Ana Lima")).toBeNull();
		});

		it("is drawn beside a short line though its break mark runs under it", async () => {
			drawTextAt((range) =>
				Array.from(document.querySelectorAll(".line-end")).some((mark) =>
					range.intersectsNode(mark),
				)
					? [{ left: 0, right: 900, top: 0, bottom: 16 }]
					: [],
			);
			showInline({ authors: code.shown });

			await clickCode(screen.getByText("added one"));

			expect(creditTo("Ana Lima")).toBeInTheDocument();
		});

		it("leaves the row holding the selection's actions to them", async () => {
			showInline({ authors: code.shown, hunks: selecting([3]) });

			await clickCode(screen.getByText("added one"));

			expect(creditTo("Ana Lima")).toBeNull();
		});

		describe("from the keyboard", () => {
			it("starts at the first line in view on Down", async () => {
				showInline({ authors: code.shown, fileDiffs: [long] });
				await scrollRowsTo(topOf(1000));

				await pressInCode("ArrowDown");

				expect(code.line).toEqual({ side: "new", number: 1000 });
			});

			it("stays on the first line when Up finds none above", async () => {
				showInline({ authors: code.shown });
				await clickCode(screen.getByText("context before"));

				await pressInCode("ArrowUp");

				expect(code.line).toEqual({ side: "new", number: 10 });
			});

			it("moves up past the header between two hunks", async () => {
				const twoHunks = changedFile([
					numberedHunk(1, 2),
					numberedHunk(20, 21),
				]);
				showInline({ authors: code.shown, fileDiffs: [twoHunks] });
				await clickCode(screen.getByText("line 20"));

				await pressInCode("ArrowUp");

				expect(code.line).toEqual({ side: "new", number: 2 });
			});

			it("moves onto a removed line in its old version", async () => {
				const oneRemoved = changedFile([
					hunkWith("@@ -10,2 +10 @@", [
						unchanged("context before", 10),
						removed("removed one", 11),
					]),
				]);
				showInline({ authors: code.shown, fileDiffs: [oneRemoved] });
				await clickCode(screen.getByText("context before"));

				await pressInCode("ArrowDown");

				expect(code.line).toEqual({ side: "old", number: 11 });
			});

			it("scrolls the line it moves to back into view", async () => {
				showInline({ authors: code.shown, fileDiffs: [long] });
				await clickCode(screen.getByText("line 1"));
				await scrollRowsTo(topOf(2001));

				await pressInCode("ArrowDown");

				expect(screen.getByText("line 2")).toBeInTheDocument();
			});

			it.each(["ArrowLeft", "ArrowRight"])(
				"leaves %s to the browser, which scrolls the code sideways",
				async (key) => {
					showInline({ authors: code.shown });
					await clickCode(screen.getByText("context before"));

					const leftToBrowser = await pressInCode(key);

					expect(leftToBrowser).toBe(true);
				},
			);
		});
	});
});
