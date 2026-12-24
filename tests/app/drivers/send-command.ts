import type { SentCommand } from "../harness/sent-command.js";

/** Sends a command through the installed transport, as `@tauri-apps/api` does. */
export function sendCommand(
	command: SentCommand,
	args: Readonly<Record<string, unknown>>,
): Promise<unknown> {
	const invoke = window.__TAURI_INTERNALS__?.invoke as (
		command: SentCommand,
		args: Readonly<Record<string, unknown>>,
	) => Promise<unknown>;

	return invoke(command, args);
}
