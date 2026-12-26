import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { TWO_COMMITS } from "./histories/commented-change.js";

const FILE = "src/main.ts";
const COMMENT = "does this need a guard?";
const ANSWER = "the guard was already there";

describe("a comment on a repository on another machine", () => {
	afterEach(teardown);

	it("reaches the agent there, whose reply shows in the tab", async () => {
		const app = await setup({ repo: TWO_COMMITS, otherMachines: true });
		await app.openOnDelta("Change main");
		await app.repo.selectCommit("Change main");
		await app.commitDetail.openFile(FILE);
		await app.composer.commentOnHunk(0);
		await app.composer.write(COMMENT);
		await app.composer.submit();
		await app.review.openPanel();
		await app.elapseUntil(
			"the thread in the tab",
			() => app.threads.ids().length > 0,
		);
		const [thread] = app.threads.ids();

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
		await app.elapseUntil(
			"the agent's reply in the tab",
			() => app.threads.replies().length > 0,
		);
		expect(app.threads.replies()).toEqual([ANSWER]);
		expect(await app.agent.reviews()).toEqual([]);
		expect(app.toasts()).toEqual([]);
	});
});
