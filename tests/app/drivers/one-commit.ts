import type { RepoSpec } from "../harness/host-client.js";

export const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
	],
};
