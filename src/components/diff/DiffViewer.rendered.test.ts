import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/diff-row-fixture.js";
import { showDiffViewer } from "../../__tests__/helpers/diff-viewer.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import DiffViewer from "./DiffViewer.svelte";

describe(DiffViewer, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("render_markdown_diff", {
			rows: [],
			whitespaceOnly: false,
		});
	});

	describe("rendering Markdown", () => {
		it("reads a renamed file at its old path too", async () => {
			const renamed = {
				...changedFile([], "docs/new.md"),
				old_path: "docs/old.md",
			};

			await showDiffViewer({ renderMode: "rendered", fileDiffs: [renamed] });

			expect(host.sent("render_markdown_diff")).toEqual([
				expect.objectContaining({
					filePath: "docs/new.md",
					oldPath: "docs/old.md",
				}),
			]);
		});

		it("waits for a file list that names the selected file", async () => {
			await showDiffViewer({
				renderMode: "rendered",
				fileDiffs: [changedFile([], "docs/other.md")],
				selectedPath: "docs/new.md",
			});

			expect(host.count("render_markdown_diff")).toBe(0);
		});
	});

	// `hidden` still lets scrollIntoView and scroll chaining move the pane, and
	// WebKit gives it a phantom scroll range, so a reader at the end of a view
	// drags the whole pane out of the window. Only `clip` has nothing to scroll.
	describe("the pane around a view that scrolls itself", () => {
		it("never scrolls around the source", async () => {
			const { container } = await showDiffViewer({
				fileDiffs: [
					changedFile([hunkWith("@@ -0,0 +1 @@", [added("first", 1)])]),
				],
			});

			const source = container.querySelector(".hunk-view");

			expect(source?.parentElement).toHaveClass("overflow-clip");
		});

		it("never scrolls around rendered Markdown", async () => {
			const { container } = await showDiffViewer({
				renderMode: "rendered",
				fileDiffs: [changedFile([], "README.md")],
			});

			const inner = container.querySelector(".rendered-diff")?.parentElement;

			expect(inner?.parentElement).toHaveClass("overflow-clip");
			expect(inner?.className).not.toMatch(
				/\boverflow-(?:auto|hidden|scroll)\b/,
			);
		});
	});
});
