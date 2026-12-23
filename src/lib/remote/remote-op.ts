import type { CommandArguments } from "../command-arguments.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { remoteErrorMessage } from "./remote-error.js";
import type { RemoteOpKind, RemoteState } from "./remote-state.svelte.js";

const OP_KINDS = {
	git_push: "push",
	git_push_force: "push",
	git_push_publish: "push",
	git_pull: "pull",
	git_fetch: "fetch",
} as const satisfies Record<string, RemoteOpKind>;

export type RemoteCommand = keyof typeof OP_KINDS;

const ALREADY_RUNNING: TrunkError = {
	code: "op_in_progress",
	message: "A remote operation is already running",
};

/**
 * Runs `talk` as the tab's one remote operation of `kind`: the toolbar shows it
 * running and holds back another until it ends. While one already runs, refuses
 * without calling `talk`, as the backend would, so the mark stays on the one running.
 * The recovery prompt stays as it stands, since only `runRemoteOp` reports there.
 */
export async function whileRemoteRuns<T>(
	remoteState: RemoteState,
	kind: RemoteOpKind,
	talk: () => Promise<T>,
): Promise<T> {
	if (remoteState.isRunning) throw ALREADY_RUNNING;
	remoteState.isRunning = true;
	remoteState.lastOp = kind;
	try {
		return await talk();
	} finally {
		remoteState.isRunning = false;
	}
}

/**
 * Whether the tab already runs a remote operation, which it then says. A gesture
 * made from a menu that opened before that operation started asks nothing and
 * leaves the running operation's state as it stands.
 */
export function refusedWhileRunning(remoteState: RemoteState): boolean {
	if (!remoteState.isRunning) return false;
	showToast(ALREADY_RUNNING.message, "error");
	return true;
}

export async function runRemoteOp<Command extends RemoteCommand>(
	remoteState: RemoteState,
	cmd: Command,
	args: CommandArguments[Command],
	successMsg: string,
): Promise<void> {
	if (refusedWhileRunning(remoteState)) return;
	const kind = OP_KINDS[cmd];
	try {
		await whileRemoteRuns(remoteState, kind, async () => {
			remoteState.error = null;
			const report = await safeInvoke(cmd, args);
			if (report) remoteState.autofetch = report;
			if (cmd === "git_fetch") remoteState.fetchCompleted();
		});
		if (remoteState.closedTabName === null) showToast(successMsg, "success");
		else
			showToast(
				`The ${kind} from ${remoteState.closedTabName} finished after its tab closed.`,
				"success",
			);
	} catch (e: unknown) {
		const error: TrunkError = isTrunkError(e)
			? e
			: { code: "unknown_error", message: String(e) };
		remoteState.failedOp = kind;
		remoteState.error = error;
		if (remoteState.closedTabName !== null)
			showToast(
				`The ${kind} from ${remoteState.closedTabName} failed after its tab closed. ${remoteErrorMessage(error, kind)}`,
				"error",
			);
	}
}

/** The toolbar's Pull: the checked-out branch, the way the repository's settings say. */
export function pullCheckedOut(
	remoteState: RemoteState,
	repoPath: string,
): Promise<void> {
	return runRemoteOp(
		remoteState,
		"git_pull",
		{ path: repoPath },
		"Pulled successfully",
	);
}

/** The toolbar's Push: the checked-out branch, to where the user's git would push it. */
export function pushCheckedOut(
	remoteState: RemoteState,
	repoPath: string,
): Promise<void> {
	return runRemoteOp(
		remoteState,
		"git_push",
		{ path: repoPath },
		"Pushed successfully",
	);
}
