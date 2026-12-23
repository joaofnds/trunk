/**
 * Starts a drive instance of Trunk in the background, over a private directory
 * that holds everything it keeps.
 */

import { spawn } from "node:child_process";
import type { EventEmitter } from "node:events";
import {
	existsSync,
	mkdirSync,
	mkdtempSync,
	openSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { repositoryName } from "../../src/lib/path.js";
import { DriveError, Instance } from "./client.js";

/** The instance renames this into place once its socket accepts connections. */
const LISTENING = "listening";
const TAB_ID = "drive-tab";
/** How often the launch looks for the listening file. It looks rather than
 *  waits for a file event, which a busy fseventsd delivers late or never. */
const LOOK_EVERY_MS = 100;

/** The stored preferences of an app that had one tab, open on `repo`. */
export function preferencesOpening(repo: string) {
	return {
		open_tabs: [{ id: TAB_ID, repoPath: repo, repoName: repositoryName(repo) }],
		active_tab_id: TAB_ID,
	};
}

/**
 * Starts the drive binary on `repo` in its own directory, created 0700 by
 * mkdtemp, and resolves once its socket accepts connections. The instance's prefs and
 * review store live under that directory, so nothing the user's own Trunk
 * keeps is read or written.
 */
export async function launch(
	binary: string,
	repo: string,
	deadlineMs: number,
): Promise<Instance> {
	const dir = mkdtempSync(join(tmpdir(), "trunk-drive-"));
	const data = join(dir, "data");
	mkdirSync(data);
	writeFileSync(
		join(data, "trunk-prefs.json"),
		JSON.stringify(preferencesOpening(repo)),
	);

	const log = openSync(join(dir, "app.log"), "a");
	const child = spawn(binary, [], {
		detached: true,
		stdio: ["ignore", log, log],
		env: { ...process.env, TRUNK_DRIVE_DIR: dir, TRUNK_DATA_DIR: data },
	});
	child.unref();

	await listeningIn(dir, child, deadlineMs);
	return new Instance(dir, deadlineMs);
}

/** What the launch waits on of the instance it started. */
export type Started = EventEmitter & { kill(): boolean };

/** Resolves once the instance started in `dir` says it accepts connections,
 *  and stops it when it has not said so in `deadlineMs`. */
export function listeningIn(
	dir: string,
	child: Started,
	deadlineMs: number,
): Promise<void> {
	return new Promise((resolve, reject) => {
		const deadline = setTimeout(() => {
			finish(new DriveError(`no socket in ${dir} after ${deadlineMs}ms`));
		}, deadlineMs);
		const looking = setInterval(() => {
			if (existsSync(join(dir, LISTENING))) finish();
		}, LOOK_EVERY_MS);
		const exited = (code: number | null) => {
			finish(
				new DriveError(`the instance exited with ${code}; see ${dir}/app.log`),
			);
		};

		function finish(error?: Error) {
			clearTimeout(deadline);
			clearInterval(looking);
			child.off("exit", exited);
			child.off("error", finish);
			if (!error) return resolve();
			// A detached instance that never announced itself would outlive the caller.
			child.kill();
			reject(error);
		}

		child.on("exit", exited);
		child.on("error", finish);
		if (existsSync(join(dir, LISTENING))) finish();
	});
}
