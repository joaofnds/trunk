import { BODY_CLAMP_LINES } from "../../../src/lib/commit/commit-body-clamp.js";
import { commitBody } from "../drivers/commit-body.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

const LONG_BODY = Array.from(
	{ length: BODY_CLAMP_LINES + 12 },
	(_, i) => `body line ${i}`,
).join("\n");

export const LONG_MESSAGE: RepoSpec = {
	steps: [
		{ step: "file", path: "first.txt", content: "one\n" },
		{ step: "commit", message: "short subject" },
		{ step: "file", path: "second.txt", content: "two\n" },
		{ step: "commit", message: `long subject\n\n${LONG_BODY}` },
	],
};

export async function openLongCommit() {
	const app = await setup({ repo: LONG_MESSAGE });
	await app.repo.open();
	await app.repo.selectCommit("long subject");
	await waitFor("the commit body", () => commitBody());
	await app.settled();

	return app;
}
