import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import type { FileDiff } from "../../lib/command-replies.js";
import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";
import { added, changedFile, hunkWith, unchanged } from "./changed-file.js";
import {
	CreditedCode,
	clickCode,
	creditTo,
	focusableCode,
	pressInCode,
} from "./credited-code.js";
import { aLineAuthor } from "./fake-line-authors.js";
import { press } from "./press-button.js";
import { repliesShown } from "./replies-shown.js";

const twoAdded = changedFile([
	hunkWith("@@ -10 +10,3 @@", [
		unchanged("context before", 10),
		added("added one", 11),
		added("added two", 12),
	]),
]);

interface CreditedLayoutProps {
	readonly authors: ShownAuthors;
	readonly fileDiffs: readonly FileDiff[];
}

/** What naming the author of the reader's line does, in whichever layout shows
 *  the code. `show` mounts that layout. */
export function describeLineCredit(
	show: (props: CreditedLayoutProps) => unknown,
) {
	describe("the credit of the reader's line", () => {
		const ana = aLineAuthor("Ana Lima", {
			commit: "fade000000000000000000000000000000000000",
			path: pathKey("src/backoff.ts"),
		});
		let code: CreditedCode;

		beforeEach(() => {
			code = CreditedCode.untilTestEnds();
			code.authors.seed(11, ana);
			show({ authors: code.shown, fileDiffs: [twoAdded] });
		});

		it("names who last changed the line clicked", async () => {
			await clickCode(screen.getByText("added one"));

			expect(creditTo("Ana Lima")).toBeInTheDocument();
		});

		it("names who last changed the line the pointer moves onto", async () => {
			await fireEvent.mouseMove(screen.getByText("added one"), { clientX: 1 });
			await repliesShown();

			expect(creditTo("Ana Lima")).toBeInTheDocument();
		});

		it("opens the commit it names", async () => {
			await clickCode(screen.getByText("added one"));

			await press(/^Show where this line last changed/);

			expect(code.opened).toEqual([ana]);
		});

		it("shows the file before the change it names", async () => {
			await clickCode(screen.getByText("added one"));

			await press("Show the file before this change");

			expect(code.openedBefore).toEqual([ana]);
		});

		it("offers no file before a change that added it", async () => {
			await clickCode(screen.getByText("added two"));

			expect(
				screen.queryByRole("button", {
					name: "Show the file before this change",
				}),
			).toBeNull();
		});

		it("moves to the next line on Down", async () => {
			await clickCode(screen.getByText("added one"));

			await pressInCode("ArrowDown");

			expect(code.line).toEqual({ side: "new", number: 12 });
		});

		it("moves to the line above on Up", async () => {
			await clickCode(screen.getByText("added two"));

			await pressInCode("ArrowUp");

			expect(code.line).toEqual({ side: "new", number: 11 });
		});

		it("opens the commit it names on Enter", async () => {
			await clickCode(screen.getByText("added one"));

			await pressInCode("Enter");

			expect(code.opened).toEqual([ana]);
		});
	});

	it("gives the code no stop in the Tab order while the credit is off", () => {
		show({ authors: CreditedCode.turnedOff().shown, fileDiffs: [twoAdded] });

		expect(focusableCode()).toBeNull();
	});
}
