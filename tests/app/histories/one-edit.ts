import type { RepoSpec } from "../harness/host-client.js";

export const ONE_EDIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a\n" },
		{ step: "commit", message: "First" },
		{ step: "file", path: "a.txt", content: "b\n" },
	],
};
