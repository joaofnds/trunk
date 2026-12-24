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
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { repositoryName } from "../../src/lib/path.js";
import { DriveError, Instance } from "./client.js";

/** The instance renames this into place once its socket accepts connections. */
const LISTENING = "listening";
const TAB_ID = "drive-tab";
/** How often a launch looks for the listening file, or a relaunch for the old
 *  process. It looks rather than waits for a file event, which a busy fseventsd
 *  delivers late or never. */
const LOOK_EVERY_MS = 100;

/** The stored preferences of an app that had one tab, open on `repo`. */
export function preferencesOpening(repo: string) {
	return {
		open_tabs: [{ id: TAB_ID, repoPath: repo, repoName: repositoryName(repo) }],
		active_tab_id: TAB_ID,
	};
}

/** The app to start, and the repository it opens. */
export interface Launch {
	readonly binary: string;
	readonly repo: string;
}

/**
 * Starts the drive binary on `repo` in its own directory, created 0700 by
 * mkdtemp, and resolves once its socket accepts connections. The instance's prefs and
 * review store live under that directory, so nothing the user's own Trunk
 * keeps is read or written.
 */
export async function launch(
	{ binary, repo }: Launch,
	deadlineMs: number,
): Promise<Instance> {
	const dir = mkdtempSync(join(tmpdir(), "trunk-drive-"));
	const data = join(dir, "data");
	mkdirSync(data);
	writeFileSync(
		join(data, "trunk-prefs.json"),
		JSON.stringify(preferencesOpening(repo)),
	);

	return start({ binary, dir }, deadlineMs);
}

/**
 * Quits the instance, which saves what it keeps, and starts `binary` in the same
 * directory, so the app comes back to what it saved as it does for a user.
 */
export async function relaunch(
	running: Instance,
	binary: string,
	deadlineMs: number,
): Promise<Instance> {
	const listening = join(running.dir, LISTENING);
	const pid = Number(pidOf(running));
	await running.request({ op: "quit" });
	await gone(pid, deadlineMs);
	// It would say the next instance is ready before that one binds its socket.
	rmSync(listening);

	return start({ binary, dir: running.dir }, deadlineMs);
}

/** The process the instance runs in, as it last announced. */
export function pidOf(instance: Instance): string {
	return readFileSync(join(instance.dir, LISTENING), "utf8").trim();
}

async function start(
	{ binary, dir }: { readonly binary: string; readonly dir: string },
	deadlineMs: number,
): Promise<Instance> {
	const log = openSync(join(dir, "app.log"), "a");
	const child = spawn(binary, [], {
		detached: true,
		stdio: ["ignore", log, log],
		env: {
			...process.env,
			TRUNK_DRIVE_DIR: dir,
			TRUNK_DATA_DIR: join(dir, "data"),
		},
	});
	child.unref();

	await listeningIn(dir, child, deadlineMs);
	return new Instance(dir, deadlineMs);
}

/** Resolves once no process has `pid`. It asks rather than waits for an exit
 *  event, since the instance may be another command's child. */
async function gone(pid: number, deadlineMs: number): Promise<void> {
	const deadline = Date.now() + deadlineMs;
	while (isRunning(pid)) {
		if (Date.now() >= deadline) {
			throw new DriveError(
				`the instance ${pid} still runs after ${deadlineMs}ms`,
			);
		}
		await pause(LOOK_EVERY_MS);
	}
}

function isRunning(pid: number): boolean {
	try {
		process.kill(pid, 0);
		return true;
	} catch {
		return false;
	}
}

/** What the launch waits on of the instance it started. */
type Started = EventEmitter & { kill(): boolean };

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
