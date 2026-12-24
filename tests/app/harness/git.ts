import { execFileSync } from "node:child_process";
import { withoutDevelopersGit } from "./git-environment.js";

/** Runs git in `repoPath` as someone at a terminal would, with none of the
 *  developer's own configuration, and answers what it printed. */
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
	});
}
