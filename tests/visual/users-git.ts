import { execFile } from "node:child_process";

/**
 * Runs the git the host will run, once. Apple's /usr/bin/git finds the real
 * binary through `xcodebuild -find git`, which on a fresh CI runner took 16 s
 * of a 20 s capture the first time (run 44649181007), and setup
 * has the time a capture does not. With SHELL empty the host takes its PATH
 * from path_helper, as `shell_env::system_path` does, so this does too. It
 * settles once git has exited, and a failure is left to the capture, which
 * reports git's own error.
 */
export function runUsersGitOnce(stopped: AbortSignal): Promise<void> {
	if (process.platform !== "darwin") return Promise.resolve();

	return new Promise((ran) => {
		execFile(
			"/usr/libexec/path_helper",
			["-s"],
			{ signal: stopped },
			(helperFailed, stdout) => {
				const path = /PATH="([^"]*)"/.exec(stdout)?.[1];
				if (helperFailed || path === undefined) return ran();

				const env = { ...process.env, PATH: path };
				execFile("git", ["--version"], { signal: stopped, env }, () => ran());
			},
		);
	});
}
