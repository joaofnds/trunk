import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export const INCOMING = `${"a long incoming line ".repeat(30)}with a trailing tab\t`;

const ONE_REWRITTEN_FILE: RepoSpec = {
	steps: [
		{ step: "file", path: "g.txt", content: "one" },
		{ step: "commit", message: "G-one" },
		{ step: "file", path: "g.txt", content: "two" },
		{ step: "commit", message: "G-two" },
		{ step: "file", path: "g.txt", content: "three" },
		{ step: "commit", message: "G-three" },
		{ step: "file", path: "g.txt", content: INCOMING },
		{ step: "commit", message: "G-four" },
	],
};

export async function openConflict() {
	const app = await setup({ repo: ONE_REWRITTEN_FILE });
	await app.repo.open();
	await app.repo.contextMenu("G-two");
	app.contextMenu.choose("Interactive Rebase...");
	await app.rebaseEditor.setAction(1, "Drop");
	await app.rebaseEditor.start();
	await waitFor("the rebase banner", () => app.staging.banner());
	await app.staging.openConflictedFile("g.txt");
	return app;
}
