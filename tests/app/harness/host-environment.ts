import { join } from "node:path";
import { writeAccounts } from "./accounts.js";
import { withoutDevelopersGit } from "./git-environment.js";

const DEFAULT_HOST = "src-tauri/target/debug/examples/app_host";
const DEFAULT_CLI = "src-tauri/target/debug/trunk";

export function hostBinary(): string {
	return process.env.TRUNK_APP_HOST ?? join(process.cwd(), DEFAULT_HOST);
}

export function cliBinary(): string {
	return process.env.TRUNK_CLI ?? join(process.cwd(), DEFAULT_CLI);
}

/** No program is there unless a test writes one. */
export function tailscaleProgram(home: string): string {
	return join(home, "no-tailscale");
}

export function accountsEnvironment(
	home: string,
	accounts: readonly string[] = ["ada"],
): NodeJS.ProcessEnv {
	const path = join(home, "accounts.plist");
	writeAccounts(path, accounts);

	return { TRUNK_ACCOUNTS: path };
}

/** Holds nothing of the developer's git. `HOME` is a fresh folder and
 *  `XDG_DATA_HOME` is dropped, so `app_data_dir()` cannot reach the installed
 *  app's store. `TRUNK_DATA_DIR` holds for the CLI too, whichever identifier
 *  `target/debug/trunk` was last built with.
 *
 *  The editor variables are dropped, or the rebase editor-pin guards pass with
 *  the production fix reverted. `SHELL` is emptied so no host spawns `$SHELL -l
 *  -i -c`. `TRUNK_TAILSCALE` and `TRUNK_LAUNCHD` keep the host off this
 *  machine's Tailscale and launchd. `TMPDIR` puts the repositories the host
 *  seeds in the home, which outlives the host. */
export function hostEnvironment(home: string): NodeJS.ProcessEnv {
	const env: NodeJS.ProcessEnv = {
		...withoutDevelopersGit(),
		HOME: home,
		TMPDIR: home,
		TRUNK_DATA_DIR: join(home, "review-store"),
		SHELL: "",
		TRUNK_TAILSCALE: tailscaleProgram(home),
		TRUNK_LAUNCHD: "absent",
	};
	delete env.XDG_DATA_HOME;

	return env;
}

export function otherMachineEnvironment(home: string): NodeJS.ProcessEnv {
	const there = join(home, "other-machine");

	return {
		...hostEnvironment(home),
		HOME: there,
		TRUNK_DATA_DIR: join(there, "review-store"),
	};
}
