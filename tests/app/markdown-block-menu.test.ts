import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_MARKDOWN_COMMITS } from "./histories/two-markdown-commits.js";

describe("the source menu of a rendered block", () => {
	afterEach(teardown);

	it("shows the block's lines in the source and lists no history", async () => {
		const app = await setup({ repo: TWO_MARKDOWN_COMMITS });
		await app.repo.open();
		await app.repo.selectCommit("edit the doc");
		await app.commitDetail.openFile("doc.md");
		await app.settled();
		await app.diffPane.showRendered();
		await app.diffPane.renderedBlockMenu("second paragraph");

		expect(app.contextMenu.items().map((entry) => entry.label)).toEqual([
			"Show in source",
		]);
		app.contextMenu.choose("Show in source");

		await expect.poll(() => app.diffPane.rendersMarkdown()).toBe(false);
		expect(app.fileHistory.listed()).toBe(false);
	});
});
