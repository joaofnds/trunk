import { execFile } from "node:child_process";

const DEADLINE_MS = 60_000;

/** Apple's /usr/bin/git finds the real binary through `xcodebuild -find git`,
 *  which took 16 s the first time on a fresh CI runner, and the run's setup has
 *  the time a capture does not. With SHELL empty the host takes its PATH from
 *  path_helper, so this does too. A failure is left to the capture, which
 *  reports git's own error. */
export function runUsersGitOnce(): Promise<void> {
	if (process.platform !== "darwin") return Promise.resolve();

	return new Promise((ran) => {
		execFile(
			"/usr/libexec/path_helper",
			["-s"],
			{ timeout: DEADLINE_MS },
			(helperFailed, stdout) => {
				const path = /PATH="([^"]*)"/.exec(stdout)?.[1];
				if (helperFailed || path === undefined) return ran();

				const env = { ...process.env, PATH: path };
				execFile("git", ["--version"], { timeout: DEADLINE_MS, env }, () =>
					ran(),
				);
			},
		);
	});
}
