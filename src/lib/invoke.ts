import { invoke } from "@tauri-apps/api/core";
import type { CommandArguments } from "./command-arguments.js";
import type {
	CommandError,
	CommandReplies,
	ErrorCode,
	UpdatePermit,
} from "./command-replies.js";
import { span } from "./perf.js";
import type { Scheduler } from "./scheduler.js";
import { isUpdateFrozen } from "./update-freeze.js";

export type CommandName = keyof CommandReplies;

type CommandWithArguments = keyof CommandArguments;

type SaveForUpdate =
	| "prefs_get"
	| "prefs_set"
	| "prefs_set_tabs"
	| "save_draft";

const pendingWork = new Set<Promise<unknown>>();

/** The callers of the last calls move on first, so a call their continuation
 *  makes is waited for too. */
export async function invokesSettled(scheduler: Scheduler): Promise<void> {
	for (;;) {
		await Promise.allSettled(pendingWork);
		await new Promise<void>((resolve) => scheduler.setTimeout(resolve, 0));
		if (pendingWork.size === 0) return;
	}
}

export async function trackPending<T>(work: Promise<T>): Promise<T> {
	pendingWork.add(work);
	try {
		return await work;
	} finally {
		pendingWork.delete(work);
	}
}

function isUpdateCommand(cmd: CommandName): boolean {
	return cmd.startsWith("updates_");
}

type WindowErrorCode = "delete_refused" | "unknown_error" | "update_preparing";

export interface TrunkError extends Omit<CommandError, "code"> {
	readonly code: ErrorCode | WindowErrorCode;
}

export function isTrunkError(e: unknown): e is TrunkError {
	return (
		typeof e === "object" &&
		e !== null &&
		"code" in e &&
		"message" in e &&
		typeof (e as { code: unknown }).code === "string" &&
		typeof (e as { message: unknown }).message === "string"
	);
}

export async function safeInvoke<
	Command extends Exclude<CommandName, CommandWithArguments>,
>(cmd: Command): Promise<CommandReplies[Command]>;
export async function safeInvoke<Command extends CommandWithArguments>(
	cmd: Command,
	args: CommandArguments[Command],
): Promise<CommandReplies[Command]>;
export async function safeInvoke(
	cmd: CommandName,
	args?: CommandArguments[CommandWithArguments],
): Promise<unknown> {
	if (isUpdateCommand(cmd)) return send(cmd, args);
	if (isUpdateFrozen()) {
		throw {
			code: "update_preparing",
			message:
				"Trunk is preparing to restart. Try again when preparation finishes.",
		} satisfies TrunkError;
	}

	return trackPending(send(cmd, args));
}

export async function invokeForUpdate<Command extends SaveForUpdate>(
	permit: UpdatePermit,
	cmd: Command,
	args: CommandArguments[Command],
): Promise<CommandReplies[Command]> {
	return trackPending(send(cmd, { ...args, __updatePermit: permit }));
}

function send<Command extends CommandName>(
	cmd: Command,
	args?: Record<string, unknown>,
): Promise<CommandReplies[Command]> {
	return span(`invoke:${cmd}`, async () => {
		try {
			return await invoke<CommandReplies[Command]>(cmd, args);
		} catch (e: unknown) {
			throw asTrunkError(e);
		}
	});
}

function asTrunkError(e: unknown): TrunkError {
	if (isTrunkError(e)) return e;
	if (typeof e !== "string") {
		return { code: "unknown_error", message: "An unexpected error occurred" };
	}

	return parseTrunkError(e) ?? { code: "unknown_error", message: e };
}

/** An error from another machine, whose Trunk sends it as JSON in a string. */
function parseTrunkError(payload: string): TrunkError | null {
	try {
		const parsed: unknown = JSON.parse(payload);
		return isTrunkError(parsed) ? parsed : null;
	} catch {
		return null;
	}
}
