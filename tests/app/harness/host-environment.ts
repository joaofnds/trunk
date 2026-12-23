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

/** Points the host at `accounts`, written as dscl prints them under `home`. */
export function accountsEnvironment(
	home: string,
	accounts: readonly string[] = ["ada"],
): NodeJS.ProcessEnv {
	const path = join(home, "accounts.plist");
	writeAccounts(path, accounts);
	return { TRUNK_ACCOUNTS: path };
}

/**
 * The host's environment, which holds nothing of the developer's git. `HOME` is a fresh
 * tempdir, and `XDG_DATA_HOME` is dropped so Linux resolves under it too, so
 * `app_data_dir()` cannot reach the installed app's store. `TRUNK_DATA_DIR`
 * names the review store inside it for the host and the CLI alike, so neither
 * follows one exported in the shell, and a `target/debug/trunk` last built by a
 * dev-config recipe (`just dev`, `dev-app`), which derives the dev identifier,
 * still writes the store the host reads. The editor variables are dropped too,
 * or the rebase editor-pin guards pass with the production fix reverted, and
 * `SHELL` is emptied so no host spawns `$SHELL -l -i -c`.
 * `TRUNK_TAILSCALE` names a client that is not there, so a host finds this
 * machine's own Tailscale and its real machines only if a `Tailnet` stand-in
 * says otherwise. `TRUNK_LAUNCHD` keeps the Sharing section's reads off this
 * Mac's launchd, its socket table and the listener's port, so a host finds no
 * listener there and starts none.
 */
export function hostEnvironment(home: string): NodeJS.ProcessEnv {
	const env: NodeJS.ProcessEnv = {
		...withoutDevelopersGit(),
		HOME: home,
		TRUNK_DATA_DIR: join(home, "review-store"),
		SHELL: "",
		TRUNK_TAILSCALE: join(home, "no-tailscale"),
		TRUNK_LAUNCHD: "absent",
	};
	delete env.XDG_DATA_HOME;

	return env;
}

/** The environment a Trunk runs in on another machine: the host's, with that
 *  machine's home and review store. */
export function otherMachineEnvironment(home: string): NodeJS.ProcessEnv {
	const there = join(home, "other-machine");

	return {
		...hostEnvironment(home),
		HOME: there,
		TRUNK_DATA_DIR: join(there, "review-store"),
	};
}
