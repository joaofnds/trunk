import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";

const WRITTEN = ["alpha", "beta", "gamma"];

const REVISED = ["alpha", "beta, revised", "gamma"];

export const STAGED = ["staged above", ...REVISED];

const REVISED_NOTES: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: `${WRITTEN.join("\n")}\n` },
		{ step: "commit", message: "write the notes" },
		{ step: "file", path: "notes.txt", content: `${REVISED.join("\n")}\n` },
		{ step: "commit", message: "revise the notes" },
		{ step: "file", path: "notes.txt", content: `${STAGED.join("\n")}\n` },
	],
};

export async function openStagedNotes() {
	const app = await setup({ repo: REVISED_NOTES });
	await app.repo.open();
	await app.staging.open();
	await app.staging.stageFile("notes.txt");

	return app;
}
