import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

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

	it("shows a renamed file's edit against its old content, not as all added", async () => {
		const app = await setup({ repo: RENAMED_MARKDOWN });
		await app.repo.open();
		await app.repo.selectCommit("move the doc");
		await app.commitDetail.openFile("new.md");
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

	it("shows a compared file's untouched content unchanged across a rename earlier in the range", async () => {
		const app = await setup({ repo: RENAMED_THEN_EDITED_ACROSS_COMPARE });
		await app.repo.open();
		await app.repo.selectCompare("A: add the doc", "C: edit the doc");
		await app.commitDetail.openFile("new.md");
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
		await app.commitDetail.openFile("new.md");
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
