import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

const FILE = "src/main.ts";
const COMMENT = "does this need a guard?";
const ANSWER = "the guard was already there";

const NUMBERED = Array.from({ length: 24 }, (_, at) => `line ${at + 1}`);

/** One line rewritten near the top: a single hunk, whose comment is on line 3. */
const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(NUMBERED) },
		{ step: "commit", message: "Add main" },
		{
			step: "file",
			path: FILE,
			content: fileOf(NUMBERED.with(2, "line 3 CHANGED")),
		},
		{ step: "commit", message: "Change main" },
	],
};

describe("a comment on a repository on another machine", () => {
	afterEach(teardown);

	it("reaches the agent there, whose reply shows in the tab", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Change main");
		await app.repo.selectCommit("Change main");
		await app.repo.openCommitFile(FILE);
		await app.composer.commentOnHunk(0);
		await app.composer.write(COMMENT);
		await app.composer.submit();
		await app.review.openPanel();
		const [thread] = await app.elapseUntil("the thread in the tab", () => {
			const showing = app.threads.ids();
			return showing.length > 0 ? showing : null;
		});

		const waiting = await app.agentOnDelta.threads();
		await app.agentOnDelta.reply(thread, ANSWER);

		expect(waiting).toEqual([
			expect.objectContaining({
				thread,
				state: "open",
				text: COMMENT,
				anchor: expect.objectContaining({
					file_path: FILE,
					start_line: 3,
					end_line: 3,
				}),
			}),
		]);
		await expect(
			app.elapseUntil("the agent's reply in the tab", () => {
				const replies = app.threads.replies();
				return replies.length > 0 ? replies : null;
			}),
		).resolves.toEqual([ANSWER]);
		expect(await app.agent.reviews()).toEqual([]);
		expect(app.toasts()).toEqual([]);
	});
});

function fileOf(lines: string[]): string {
	return `${lines.join("\n")}\n`;
}
