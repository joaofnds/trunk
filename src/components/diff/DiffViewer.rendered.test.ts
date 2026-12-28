import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { showDiffViewer } from "../../__tests__/helpers/diff/diff-viewer.js";
import { documentReading } from "../../__tests__/helpers/diff/rendered-diff.js";
import { RENDERED_DIFF } from "../../__tests__/helpers/diff-parts.js";
import { listedFile } from "../../__tests__/helpers/listed-file.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { textOf } from "../../__tests__/helpers/shown-text.js";
import { pathKey } from "../../lib/files/file-status.js";
import DiffViewer from "./DiffViewer.svelte";

describe(DiffViewer, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("render_markdown_diff", {
			rows: [],
			changedLines: [],
			whitespaceOnly: false,
		});
	});

	describe("rendering Markdown", () => {
		it("reads a renamed file at its old path too", async () => {
			const renamed = {
				...changedFile([], "docs/new.md"),
				old_path: "docs/old.md",
			};

			await showDiffViewer({ renderMode: "rendered", file: renamed });

			expect(host.sent("render_markdown_diff")).toEqual([
				expect.objectContaining({
					filePath: "docs/new.md",
					oldPath: "docs/old.md",
				}),
			]);
		});

		it("reads a file as soon as it is listed, before its lines arrive", async () => {
			await showDiffViewer({
				renderMode: "rendered",
				file: null,
				listed: listedFile("docs/new.md"),
				loading: true,
			});

			expect(host.sent("render_markdown_diff")).toEqual([
				expect.objectContaining({ filePath: "docs/new.md" }),
			]);
		});

		it("says once that a file's whitespace changes are hidden", async () => {
			host.seedResponse("render_markdown_diff", {
				...documentReading("alpha"),
				whitespaceOnly: true,
			});

			await showDiffViewer({
				renderMode: "rendered",
				file: {
					...changedFile([], "README.md"),
					hidden_whitespace_changes: 1,
				},
			});

			expect(screen.getAllByText(/whitespace/i).map(textOf)).toEqual([
				"1 whitespace change is hidden",
			]);
		});

		it("waits for the selected file", async () => {
			await showDiffViewer({
				renderMode: "rendered",
				file: null,
				path: pathKey("docs/new.md"),
			});

			expect(host.count("render_markdown_diff")).toBe(0);
		});

		it("says why a file cannot be rendered", async () => {
			host.refuses("render_markdown_diff", {
				code: "git_error",
				message: "object not found",
			});

			await showDiffViewer({
				renderMode: "rendered",
				file: changedFile([], "docs/new.md"),
			});

			expect(await screen.findByRole("alert")).toHaveTextContent(
				/Could not render this diff\s*object not found/,
			);
		});
	});

	// `hidden` still lets scrollIntoView and scroll chaining move the pane, and
	// WebKit gives it a phantom scroll range, so a reader at the end of a view
	// drags the whole pane out of the window. Only `clip` has nothing to scroll.
	describe("the pane around a view that scrolls itself", () => {
		it("never scrolls around the source", async () => {
			const { container } = await showDiffViewer({
				file: changedFile([hunkWith("@@ -0,0 +1 @@", [added("first", 1)])]),
			});

			const source = container.querySelector('[data-pane="hunk"]');

			expect(source?.parentElement).toHaveClass("overflow-clip");
		});

		it("never scrolls around rendered Markdown", async () => {
			const { container } = await showDiffViewer({
				renderMode: "rendered",
				file: changedFile([], "README.md"),
			});

			const inner = container.querySelector(RENDERED_DIFF)?.parentElement;

			expect(inner?.parentElement).toHaveClass("overflow-clip");
			expect(inner?.className).not.toMatch(
				/\boverflow-(?:auto|hidden|scroll)\b/,
			);
		});
	});
});
