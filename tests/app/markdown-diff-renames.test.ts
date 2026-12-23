import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** A markdown file renamed in its second commit with one paragraph edited,
 *  the shape of a moved rules file. The file list already pairs the rename;
 *  the rendered view must read the before side from the old name. */
const RENAMED_MARKDOWN: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "old.md",
			content:
				"# Title\n\nfirst paragraph\n\nsecond paragraph\n\nthird paragraph\n",
		},
		{ step: "commit", message: "base" },
		{ step: "removeFile", path: "old.md" },
		{
			step: "file",
			path: "new.md",
			content:
				"# Title\n\nfirst paragraph\n\nsecond paragraph\n\nchanged third paragraph\n",
		},
		{ step: "commit", message: "move the doc" },
	],
};

/** Three commits: A renames nothing, B renames doc.md to new.md, C edits
 *  new.md. Comparing base A to target C pairs the rename across the whole
 *  range; the before side must read at A, where doc.md still holds its
 *  original content, not at C's parent B, where doc.md is already gone. */
const RENAMED_THEN_EDITED_ACROSS_COMPARE: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
		},
		{ step: "commit", message: "A: add the doc" },
		{ step: "removeFile", path: "doc.md" },
		{
			step: "file",
			path: "new.md",
			content: "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
		},
		{ step: "commit", message: "B: rename the doc" },
		{
			step: "file",
			path: "new.md",
			content: "# Title\n\nfirst paragraph\n\nchanged second paragraph\n",
		},
		{ step: "commit", message: "C: edit the doc" },
	],
};

/** Same shape as above but with no edit at C: the rename is the only change in
 *  the range. Every block must render unchanged, not just the untouched ones. */
const RENAMED_ONLY_ACROSS_COMPARE: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
		},
		{ step: "commit", message: "A: add the doc" },
		{ step: "removeFile", path: "doc.md" },
		{
			step: "file",
			path: "new.md",
			content: "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
		},
		{ step: "commit", message: "B: rename the doc" },
		{ step: "file", path: "unrelated.md", content: "# Unrelated\n" },
		{ step: "commit", message: "C: unrelated change" },
	],
};

describe("the rendered markdown diff of a renamed file", () => {
	afterEach(teardown);

	// The before side is read under the old name, since nothing exists under the
	// new one at the parent.
	it("shows a renamed file's edit against its old content, not as all added", async () => {
		const app = await setup({ repo: RENAMED_MARKDOWN });
		await app.repo.open();
		await app.repo.selectCommit("move the doc");
		await app.repo.openCommitFile("new.md");
		await app.settled();
		await app.diffPane.showRendered();
		await app.diffPane.showFullFile();

		const unchanged = await waitFor("the untouched rendered blocks", () => {
			const blocks = app.diffPane.renderedUnchanged();
			return blocks.includes("second paragraph") ? blocks : null;
		});

		expect(unchanged).toEqual(["Title", "first paragraph", "second paragraph"]);
		expect(app.diffPane.renderedWordAdded()).toEqual(["changed"]);
		expect(app.diffPane.renderedAdded()).toEqual([]);
	});

	// The rename happened at B, between base A and target C, so C's parent no
	// longer holds the old path and only the compare base does.
	it("shows a compared file's untouched content unchanged across a rename earlier in the range", async () => {
		const app = await setup({ repo: RENAMED_THEN_EDITED_ACROSS_COMPARE });
		await app.repo.open();
		await app.repo.selectCompare("A: add the doc", "C: edit the doc");
		await app.repo.openCompareFile("new.md");
		await app.settled();
		await app.diffPane.showRendered();
		await app.diffPane.showFullFile();

		const unchanged = await waitFor("the untouched rendered blocks", () => {
			const blocks = app.diffPane.renderedUnchanged();
			return blocks.includes("first paragraph") ? blocks : null;
		});

		expect(unchanged).toEqual(["Title", "first paragraph"]);
		expect(app.diffPane.renderedAdded()).toEqual([]);
	});

	it("shows every block unchanged when a rename is the only change across the compared range", async () => {
		const app = await setup({ repo: RENAMED_ONLY_ACROSS_COMPARE });
		await app.repo.open();
		await app.repo.selectCompare("A: add the doc", "C: unrelated change");
		await app.repo.openCompareFile("new.md");
		await app.settled();
		await app.diffPane.showRendered();
		await app.diffPane.showFullFile();

		const unchanged = await waitFor("the untouched rendered blocks", () => {
			const blocks = app.diffPane.renderedUnchanged();
			return blocks.includes("second paragraph") ? blocks : null;
		});

		expect(unchanged).toEqual(["Title", "first paragraph", "second paragraph"]);
		expect(app.diffPane.renderedAdded()).toEqual([]);
	});
});
