import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";

const FILE = "README.md";

const REPO: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "# Project\n\nBefore.\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "# Project\n\nAfter.\n" },
	],
};

export async function openMarkdownDiff() {
	const app = await setup({ repo: REPO });
	await app.repo.open();
	await app.staging.open();
	await app.staging.openFile(FILE);

	return app;
}
