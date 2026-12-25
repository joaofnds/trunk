import type { AppDriver } from "../drivers/index.js";
import type { RepoSpec } from "../harness/host-client.js";
import { waitFor } from "../harness/wait.js";
import { fileOf } from "./file-of.js";

export const COMMIT = "Change main";
export const FILE = "src/main.ts";

const NUMBERED = Array.from({ length: 24 }, (_, at) => `line ${at + 1}`);

/** One line rewritten near the end, so its hunk has unchanged lines above it to
 *  open. */
export const LATE_CHANGE: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(NUMBERED) },
		{ step: "commit", message: "Add main" },
		{
			step: "file",
			path: FILE,
			content: fileOf(NUMBERED.with(19, "line 20 CHANGED")),
		},
		{ step: "commit", message: COMMIT },
	],
};

/** Comments the change in the diff on show, and answers with the reply an agent
 *  makes to that comment from outside the app. */
export async function commentedDiff(
	app: AppDriver,
): Promise<{ agentReplies: () => Promise<void> }> {
	await app.composer.commentOnHunk(0);
	await app.composer.write("this line needs a look");
	await app.composer.submit();
	await waitFor("the comment under its line", () =>
		app.diffPane.commentRows().length === 1 ? true : null,
	);
	await app.settled();

	return {
		agentReplies: async () => {
			const [{ thread }] = await app.agent.threads();
			await app.agent.reply(thread, "the guard was already there");
			await app.events.reviewStoreChanged();
			await app.elapseUntil("the agent's reply under the line", () =>
				app.diffPane
					.commentRows()
					.some((row) => row.includes("the guard was already there"))
					? true
					: null,
			);
			await app.settled();
		},
	};
}
