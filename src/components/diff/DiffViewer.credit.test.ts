import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import {
	CreditedCode,
	clickCode,
} from "../../__tests__/helpers/credited-code.js";
import { preferencesWith } from "../../__tests__/helpers/diff-preferences.js";
import { showDiffViewer } from "../../__tests__/helpers/diff-viewer.js";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { pathKey } from "../../lib/files/file-status.js";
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
				const ana = aLineAuthor("Ana Lima", {
					commit: "fade000000000000000000000000000000000000",
					path: pathKey("README.md"),
				});
				const code = CreditedCode.untilTestEnds();
				code.authors.seed(1, ana);
				await showDiffViewer({
					authors: code.shown,
					fileDiffs: [
						changedFile(
							[hunkWith("@@ -0,0 +1 @@", [added("Read me first", 1)])],
							"README.md",
						),
					],
					preferences: preferencesWith({ layoutMode }),
					contentMode,
				});
				await clickCode(screen.getByText("Read me first"));

				await press("Show the file before this change");

				expect(code.openedBefore).toEqual([ana]);
			},
		);
	});
});
