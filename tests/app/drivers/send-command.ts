import type { SentCommand } from "../harness/sent-command.js";

export function sendCommand(
	command: SentCommand,
	args: Readonly<Record<string, unknown>>,
): Promise<unknown> {
	const internals = window.__TAURI_INTERNALS__;
	if (!internals) throw new Error("no application is installed to send from");

	return internals.invoke(command, args);
}
