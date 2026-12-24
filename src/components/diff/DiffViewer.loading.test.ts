import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import { nonMergeCommit } from "../../__tests__/helpers/diff-panel-files.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import {
	type DiffViewerProps,
	showDiffViewer,
} from "../../__tests__/helpers/diff-viewer.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import DiffViewer from "./DiffViewer.svelte";

const readme = changedFile(
	[hunkWith("@@ -0,0 +1 @@", [added("Read me first", 1)])],
	"README.md",
);
const listedReadme = changedFile([], "README.md");

describe(DiffViewer, () => {
	beforeEach(() => {
		RepositoryReadHost.untilTestEnds().seedResponse("render_markdown_diff", {
			rows: [],
			whitespaceOnly: false,
		});
	});

	// A write anywhere in the repository reads the open diff again, and the diff
	// on screen stays true until the read ends.
	describe("while a diff loads", () => {
		it("keeps the diff on screen", async () => {
			await showDiffViewer({
				load: loadWith({ loading: true }),
				fileDiffs: [readme],
			});

			expect(screen.getByText("Read me first")).toBeInTheDocument();
			expect(screen.queryByText("Loading diff…")).toBeNull();
		});

		it("keeps a binary file's row on screen, which has no hunks", async () => {
			const { container } = await showDiffViewer({
				load: loadWith({ loading: true }),
				fileDiffs: [{ ...binaryFile(), path: "assets/font.woff2" }],
			});

			expect(container.querySelector(".binary-row")).not.toBeNull();
			expect(screen.queryByText("Loading diff…")).toBeNull();
		});

		it.each<{ what: string; props: Partial<DiffViewerProps> }>([
			{ what: "there is no file yet", props: {} },
			{
				what: "the file is only listed, without its hunks",
				props: { fileDiffs: [listedReadme] },
			},
			{
				what: "the diff on hand is another file's",
				props: { fileDiffs: [readme], selectedPath: "docs/other.md" },
			},
		])("says so when $what", async ({ props }) => {
			await showDiffViewer({ load: loadWith({ loading: true }), ...props });

			expect(screen.getByText("Loading diff…")).toBeInTheDocument();
			expect(screen.queryByText("Read me first")).toBeNull();
		});
	});

	describe("once the window speaks of another commit", () => {
		it.each<{
			what: string;
			props?: Partial<DiffViewerProps>;
			error?: string;
		}>([
			{ what: "nothing" },
			{ what: "a loaded diff", props: { fileDiffs: [readme] } },
			{
				what: "the sign of an empty commit",
				props: { emptyCommit: true, commitDetail: nonMergeCommit },
			},
			{
				what: "a rendered Markdown file",
				props: { renderMode: "rendered", fileDiffs: [listedReadme] },
			},
			{ what: "a failure to load", error: "the read failed" },
		])(
			"says it is loading in place of $what",
			async ({ props = {}, error = null }) => {
				await showDiffViewer({
					...props,
					load: loadWith({ superseded: true, error }),
				});

				expect(screen.getByText("Loading diff…")).toBeInTheDocument();
			},
		);
	});
});
