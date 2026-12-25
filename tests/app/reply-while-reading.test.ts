import { afterEach, describe, expect, it } from "vitest";
import { iconButton, pressIconButton } from "./drivers/dom.js";
import { setup, teardown } from "./harness/index.js";
import {
	COMMIT,
	commentedDiff,
	FILE,
	LATE_CHANGE,
} from "./histories/reply-while-reading.js";

describe("a reply arriving while its commit is read", () => {
	afterEach(teardown);

	it("leaves the selected lines selected", async () => {
		const app = await setup({ repo: LATE_CHANGE });
		await app.repo.open();
		await app.repo.selectCommit(COMMIT);
		await app.commitDetail.openFile(FILE);
		const { agentReplies } = await commentedDiff(app);
		await app.composer.selectNewLine(20);

		await agentReplies();

		expect(app.composer.canCommentOnSelection()).toBe(true);
	});

	it("leaves the unchanged lines above a hunk open", async () => {
		const app = await setup({ repo: LATE_CHANGE });
		await app.repo.open();
		await app.repo.selectCommit(COMMIT);
		await app.commitDetail.openFile(FILE);
		const { agentReplies } = await commentedDiff(app);
		await pressIconButton("Show 16 unchanged lines above", document);
		await iconButton("Collapse unchanged lines", document);

		await agentReplies();

		expect(app.diffPane.contextLines()).toContain("line 1");
	});

	it("leaves the commit's folded folders folded", async () => {
		const app = await setup({ repo: LATE_CHANGE });
		await app.repo.open();
		await app.repo.selectCommit(COMMIT);
		await pressIconButton("Switch to tree view", document);
		await app.commitDetail.openFile(FILE);
		const { agentReplies } = await commentedDiff(app);
		await pressIconButton("Collapse all directories", document);
		await iconButton("Expand all directories", document);

		await agentReplies();

		expect(app.commitDetail.files()).toEqual([]);
	});

	it("leaves the lines selected in a rebase's diff selected", async () => {
		const app = await setup({ repo: LATE_CHANGE });
		await app.repo.open();
		await app.repo.contextMenu("Add main");
		app.contextMenu.choose("Interactive Rebase...");
		await app.rebaseEditor.focus(COMMIT);
		await app.rebaseEditor.openFile(FILE);
		const { agentReplies } = await commentedDiff(app);
		await app.composer.selectNewLine(20);

		await agentReplies();

		expect(app.composer.canCommentOnSelection()).toBe(true);
	});
});
