import { invoke } from "@tauri-apps/api/core";
import type { CommandArguments } from "./command-arguments.js";
import type {
	CommandError,
	CommandReplies,
	UpdatePermit,
} from "./command-replies.js";
import { span } from "./perf.js";
import type { Scheduler } from "./scheduler.js";
import { TrunkError } from "./trunk-error.js";
import { isUpdateFrozen } from "./update-freeze.js";
import { inWindowWords } from "./window-words.js";

export type CommandName = keyof CommandReplies;

type CommandWithArguments = keyof CommandArguments;

type SaveForUpdate =
	| "prefs_get"
	| "prefs_set"
	| "prefs_set_tabs"
	| "save_draft";

interface SentTo {
	readonly cmd: CommandName;
	readonly repository: string | null;
}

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
		throw new TrunkError({
			code: "update_preparing",
			message:
				"Trunk is preparing to restart. Try again when preparation finishes.",
		});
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
		} catch (error: unknown) {
			const repository = typeof args?.path === "string" ? args.path : null;
			throw asTrunkError(error, { cmd, repository });
		}
	});
}

function asTrunkError(rejection: unknown, sent: SentTo): TrunkError {
	if (isCommandError(rejection)) return inTheWindow(rejection, sent);

	const repository = sent.repository;
	if (typeof rejection !== "string") {
		return new TrunkError({
			code: "unknown_error",
			message: "An unexpected error occurred",
			repositoryPath: repository,
		});
	}

	return (
		sentAsJson(rejection, sent) ??
		new TrunkError({
			code: "unknown_error",
			message: rejection,
			repositoryPath: repository,
		})
	);
}

function inTheWindow(
	error: CommandError,
	{ cmd, repository }: SentTo,
): TrunkError {
	return new TrunkError({
		...error,
		message: inWindowWords(error, cmd),
		repositoryPath: repository,
	});
}

/** Another machine's Trunk sends an error as JSON in a string. */
function sentAsJson(payload: string, sent: SentTo): TrunkError | null {
	try {
		const parsed: unknown = JSON.parse(payload);
		return isCommandError(parsed) ? inTheWindow(parsed, sent) : null;
	} catch {
		return null;
	}
}

function isCommandError(sent: unknown): sent is CommandError {
	return (
		typeof sent === "object" &&
		sent !== null &&
		"code" in sent &&
		"message" in sent &&
		typeof sent.code === "string" &&
		typeof sent.message === "string"
	);
}
