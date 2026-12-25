import type { CommandArguments } from "../../../src/lib/command-arguments.js";
import type { CommandReplies } from "../../../src/lib/command-replies.js";
import type { CommandName } from "../../../src/lib/invoke.js";

type PluginCommand = `plugin:${string}`;

/** What the frontend sends through Tauri: one of Trunk's commands, or a plugin's. */
export type SentCommand = CommandName | PluginCommand;

type ArgumentlessCommand = Exclude<CommandName, keyof CommandArguments>;

/** What each command carries. */
export type SentArguments = CommandArguments &
	Readonly<Record<ArgumentlessCommand, Readonly<Record<string, never>>>> &
	Readonly<Record<PluginCommand, Readonly<Record<string, unknown>>>>;

/** What each command answers. */
export type Replies = CommandReplies & Readonly<Record<PluginCommand, unknown>>;

export interface InvokeRecord {
	readonly cmd: SentCommand;
	readonly args: Readonly<Record<string, unknown>>;
}
