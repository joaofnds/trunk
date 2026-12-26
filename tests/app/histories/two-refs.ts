import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

const TWO_REFS_ON_ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "base.txt", content: "base" },
		{ step: "commit", message: "Base" },
		{ step: "branch", name: "topic" },
	],
};

export async function openTwoRefs() {
	const app = await setup({ repo: TWO_REFS_ON_ONE_COMMIT });
	await app.repo.open();
	await waitFor("the main pill", () =>
		app.refPills.labels().includes("main") ? true : null,
	);

	return app;
}
