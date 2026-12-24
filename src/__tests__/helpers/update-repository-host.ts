import type { Anchor, Draft } from "../../lib/command-replies.js";
import type { CommandName } from "../../lib/invoke.js";
import { PreferencesHost } from "./preferences-host.js";

/** A repository that keeps the comment being written, and can refuse to save it or to
 *  read one preference. */
export class UpdateRepositoryHost extends PreferencesHost {
	draft: Draft | null = null;
	failSave = false;
	failPreference: string | null = null;

	override async invoke<T>(
		command: CommandName,
		args: unknown = {},
		onReply?: (value: T) => void,
	): Promise<T> {
		const input = args as Record<string, unknown>;
		if (command === "prefs_get" && input.key === this.failPreference) {
			throw new Error("preference unavailable");
		}

		if (command === "save_draft") {
			if (this.failSave) throw new Error("draft disk unavailable");

			this.draft = {
				text: String(input.text),
				anchor: input.anchor as Anchor,
				whole_file: input.wholeFile === true,
			};
			this.requests.push({ cmd: command, args: input });
			onReply?.(null as T);
			return null as T;
		}

		if (command === "get_draft") {
			onReply?.(this.draft as T);
			return this.draft as T;
		}

		return super.invoke<T>(command, args, onReply);
	}
}
