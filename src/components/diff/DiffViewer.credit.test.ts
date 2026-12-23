import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { showDiffViewer } from "../../__tests__/helpers/diff-viewer.js";
import {
	aLineAuthor,
	FakeLineAuthors,
} from "../../__tests__/helpers/fake-line-authors.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import type { LineAuthor } from "../../lib/line-author.js";
import { LineCredit } from "../../lib/line-credit.svelte.js";
import DiffViewer from "./DiffViewer.svelte";

describe(DiffViewer, () => {
	describe("a line's credit", () => {
		it.each([
			{ layoutMode: "inline", contentMode: "hunk" },
			{ layoutMode: "inline", contentMode: "full" },
			{ layoutMode: "split", contentMode: "hunk" },
		] as const)(
			"opens the file before the credited change in the $layoutMode $contentMode view",
			async ({ layoutMode, contentMode }) => {
				drawTextAt([]);
				onTestFinished(forgetTextBoxes);
				const ana = aLineAuthor("Ana Lima", {
					commit: "fade000000000000000000000000000000000000",
					path: "README.md",
				});
				const authors = new FakeLineAuthors();
				authors.seed(1, ana);
				const opened: LineAuthor[] = [];
				await showDiffViewer({
					fileDiffs: [
						changedFile(
							[hunkWith("@@ -0,0 +1 @@", [added("Read me first", 1)])],
							"README.md",
						),
					],
					layoutMode,
					contentMode,
					credit: new LineCredit({
						authors,
						enabled: () => true,
						sides: () => ({
							before: { type: "commit", oid: "decade" },
							after: { type: "commit", oid: "c0ffee" },
						}),
						ignoreWhitespace: () => false,
						capacity: 10,
						leaveListsOut: () => {},
					}),
					onopenbefore: (author) => opened.push(author),
				});
				await fireEvent.click(screen.getByText("Read me first"));
				await repliesShown();

				await press("Show the file before this change");

				expect(opened).toEqual([ana]);
			},
		);
	});
});
