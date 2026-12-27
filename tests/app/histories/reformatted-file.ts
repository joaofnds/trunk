import { git } from "../harness/git.js";
import type { RepoSpec } from "../harness/host-client.js";

export const REFORMATTED: RepoSpec = {
	steps: [
		{ step: "file", path: "retry.ts", content: "const x=1;\nlast();\n" },
		{ step: "commit", message: "add retry" },
		{ step: "file", path: "retry.ts", content: "const x = 1;\nlast();\n" },
		{ step: "commit", message: "reformat" },
	],
};

export function listingTheReformat(repoPath: string): string {
	return git(repoPath, ["rev-parse", "HEAD"]);
}
