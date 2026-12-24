import type { CommandName } from "../../../src/lib/invoke.js";

/** What the frontend sends through Tauri: one of Trunk's commands, or a plugin's. */
export type SentCommand = CommandName | `plugin:${string}`;

export interface InvokeRecord {
	readonly cmd: SentCommand;
	readonly args: Readonly<Record<string, unknown>>;
}
