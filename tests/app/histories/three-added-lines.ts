import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";
import { fileOf } from "./file-of.js";

const FILE = "src/main.ts";

const COMMITTED = ["line 1", "line 2", "line 3"];

const WORKING = [...COMMITTED, "extra a", "extra b", "extra c"];

const THREE_ADDED_LINES: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(COMMITTED) },
		{ step: "commit", message: "Add main" },
		{ step: "file", path: FILE, content: fileOf(WORKING) },
	],
};

export async function openThreeAddedLines() {
	const app = await setup({ repo: THREE_ADDED_LINES });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile(FILE);
	await waitFor("the file's hunk", () =>
		app.staging.addedLines().length === 3 ? true : null,
	);
	await app.settled();

	return app;
}
