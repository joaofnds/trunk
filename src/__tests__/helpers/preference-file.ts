import type { CommandArguments } from "../../lib/command-arguments.js";
import type { CommandError, TabSession } from "../../lib/command-replies.js";

export class PreferenceFile extends Map<string, unknown> {
	readonly #unreadable = new Map<string, CommandError>();

	/** What the application gets, where `get` tells a test what the file holds. */
	read(key: string): unknown {
		const error = this.#unreadable.get(key);
		if (error) throw error;

		return this.get(key) ?? null;
	}

	refuseReadsOf(key: string, error: CommandError): void {
		this.#unreadable.set(key, error);
	}

	override clear(): void {
		super.clear();
		this.#unreadable.clear();
	}

	get tabSession(): TabSession {
		return {
			writer: 1,
			tabs: this.get("open_tabs") ?? null,
			tabGroups: this.get("tab_groups") ?? null,
			activeTabId: this.get("active_tab_id") ?? null,
		};
	}

	saveTabs(args: CommandArguments["prefs_set_tabs"]): void {
		this.set("open_tabs", args.tabs);
		this.set("tab_groups", args.tabGroups);
		this.set("active_tab_id", args.activeTabId);
	}
}
