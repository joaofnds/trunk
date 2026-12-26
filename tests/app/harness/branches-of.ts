import { git } from "./git.js";

export function branchesOf(repoPath: string): string[] {
	return git(repoPath, ["branch", "--format=%(refname:short)"])
		.split("\n")
		.filter(Boolean);
}
