import { execFileSync } from "node:child_process";
import { withoutDevelopersGit } from "./git-environment.js";

export function git(
	repoPath: string,
	args: readonly string[],
	{ env, input }: { env?: NodeJS.ProcessEnv; input?: string | Buffer } = {},
): string {
	return execFileSync("git", args, {
		cwd: repoPath,
		env: { ...withoutDevelopersGit(), ...env },
		input,
		encoding: "utf8",
		stdio: "pipe",
	});
}
