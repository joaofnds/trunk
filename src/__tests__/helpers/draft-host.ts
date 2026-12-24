import type { HostChannel } from "../../../tests/app/harness/internals.js";
import type { Anchor, Draft } from "../../lib/command-replies.js";
import type { CommandName } from "../../lib/invoke.js";

export class DraftHost implements HostChannel {
	draft: Draft | null = null;
	readonly threads: Record<string, unknown>[] = [];
	private readonly held = new Map<string, Promise<void>>();
	readonly entered = new Set<string>();

	hold(command: CommandName): () => void {
		let release = () => {};
		this.held.set(
			command,
			new Promise<void>((resolve) => {
				release = resolve;
			}),
		);
		return () => {
			this.held.delete(command);
			release();
		};
	}

	onEvent(): void {}

	async invoke<T>(
		command: CommandName,
		args: Record<string, unknown> = {},
	): Promise<T> {
		this.entered.add(command);
		const snapshot = this.draft;
		const held = this.held.get(command);
		this.held.delete(command);
		await held;
		let result: unknown = null;
		switch (command) {
			case "prefs_get":
				break;
			case "get_draft":
				result = snapshot;
				break;
			case "save_draft":
				this.draft = {
					text: String(args.text),
					anchor: args.anchor as Anchor,
					whole_file: args.wholeFile === true,
				};
				break;
			case "delete_draft":
				this.draft = null;
				break;
			case "add_thread":
				this.threads.push(args);
				this.draft = null;
				break;
			default:
				throw new Error(`Unsupported command: ${command}`);
		}
		return result as T;
	}
}
