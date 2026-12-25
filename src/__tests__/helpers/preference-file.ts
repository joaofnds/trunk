import type { CommandArguments } from "../../lib/command-arguments.js";
import type { TabSession } from "../../lib/command-replies.js";

/** The preferences file, by key, and the tab strip the backend reads and writes
 *  across three of them. */
export class PreferenceFile extends Map<string, unknown> {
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
