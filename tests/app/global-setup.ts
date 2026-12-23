import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { HOME_PREFIX } from "./harness/host-client.js";

/**
 * Gives the run one folder for the homes its hosts are given, and removes it when
 * the run is over. A shell removes it once this process no longer holds the
 * shell's input open, so a run that is killed leaves no home behind either. The
 * shell leads its own group, since Ctrl-C ends every process in the run's. The
 * names are short because a home holds sockets, whose paths the system caps at
 * about a hundred characters.
 */
export function setup(): () => Promise<void> {
	const homes = mkdtempSync(join(tmpdir(), "trunk-"));
	process.env[HOME_PREFIX] = `${homes}/`;
	const removal = spawn(
		"/bin/sh",
		["-c", 'while read -r _; do :; done; rm -rf "$0"', homes],
		{ stdio: ["pipe", "ignore", "ignore"], detached: true },
	);

	return async () => {
		removal.stdin.end();
		await once(removal, "exit");
	};
}
