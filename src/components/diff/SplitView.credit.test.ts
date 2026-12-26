import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { COMMIT_SIDES } from "../../__tests__/helpers/credited-reader.js";
import {
	CreditedCode,
	clickCode,
	creditTo,
	pressInCode,
} from "../../__tests__/helpers/diff/credited-code.js";
import {
	selecting,
	showSideBySide,
} from "../../__tests__/helpers/diff/shown-hunks.js";
import { halvesOf } from "../../__tests__/helpers/diff/split-halves.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { pathKey } from "../../lib/files/file-status.js";
import type { LineSide } from "../../lib/files/shown-file.js";
import SplitView from "./SplitView.svelte";

function contextIn(side: LineSide): HTMLElement {
	return within(halvesOf("context before")[side]).getByText("context before");
}

describe(SplitView, () => {
	describe("the credit of the reader's line", () => {
		const ana = aLineAuthor("Ana Lima", {
			commit: "fade000000000000000000000000000000000000",
			path: pathKey("src/backoff.ts"),
		});
		let code: CreditedCode;

		beforeEach(() => {
			code = CreditedCode.turnedOn();
			code.authors.seed(10, ana);
			showSideBySide({ authors: code.shown });
		});

		it("reads the lines shown of the commit before the change for the old half", async () => {
			await clickCode(contextIn("old"));

			expect(code.authors.asked).toEqual([
				{
					side: COMMIT_SIDES.before,
					path: "src/main.ts",
					lines: { first: 10, last: 12 },
					shownId: null,
					ignoreWhitespace: false,
				},
			]);
		});

		it("is for the line of the half clicked", async () => {
			await clickCode(contextIn("new"));

			expect(creditTo("Ana Lima")).toBeInTheDocument();
			expect(code.line).toEqual({ side: "new", number: 10 });
		});

		it("is for the line of the half the pointer moves onto", async () => {
			await fireEvent.mouseMove(contextIn("old"), { clientX: 1 });
			await repliesShown();

			expect(creditTo("Ana Lima")).toBeInTheDocument();
			expect(code.line).toEqual({ side: "old", number: 10 });
		});

		it.each(["old", "new"] as const)(
			"shows the file before the change it names from the %s half",
			async (side) => {
				await clickCode(contextIn(side));

				await press("Show the file before this change");

				expect(code.openedBefore).toEqual([ana]);
			},
		);

		describe("from the keyboard", () => {
			it.each([
				["ArrowDown", "new"],
				["ArrowLeft", "old"],
			] as const)(
				"starts at the first line in view on %s, in the %s half",
				async (key, side) => {
					await pressInCode(key);

					expect(code.line).toEqual({ side, number: 10 });
				},
			);

			it("moves down its own half on Down", async () => {
				await clickCode(contextIn("old"));

				await pressInCode("ArrowDown");

				expect(code.line).toEqual({ side: "old", number: 11 });
			});

			it("moves up its own half on Up", async () => {
				await clickCode(screen.getByText("added one"));

				await pressInCode("ArrowUp");

				expect(code.line).toEqual({ side: "new", number: 10 });
			});

			it("stays where its half has no line below", async () => {
				await clickCode(screen.getByText("added one"));

				await pressInCode("ArrowDown");

				expect(code.line).toEqual({ side: "new", number: 11 });
			});

			it("crosses to the old half of its row on Left", async () => {
				await clickCode(screen.getByText("added one"));

				await pressInCode("ArrowLeft");

				expect(code.line).toEqual({ side: "old", number: 11 });
			});

			it("crosses to the new half of its row on Right", async () => {
				await clickCode(contextIn("old"));

				await pressInCode("ArrowRight");

				expect(code.line).toEqual({ side: "new", number: 10 });
			});

			it("stays where the other half of its row is empty", async () => {
				await clickCode(screen.getByText("removed two"));

				await pressInCode("ArrowRight");

				expect(code.line).toEqual({ side: "old", number: 12 });
			});
		});
	});

	describe("the credit in a row holding the selection's actions", () => {
		const ADDED_LINE = 3;

		beforeEach(() => {
			const code = CreditedCode.turnedOn();
			code.authors.seed(11, aLineAuthor("Ana Lima"));
			showSideBySide({
				authors: code.shown,
				hunks: selecting([ADDED_LINE]),
			});
		});

		it("leaves the half they stand on to them", async () => {
			await clickCode(screen.getByText("added one"));

			expect(creditTo("Ana Lima")).toBeNull();
		});

		it("is drawn in the other half", async () => {
			await clickCode(screen.getByText("removed one"));

			expect(creditTo("Ana Lima")).toBeInTheDocument();
		});
	});
});
