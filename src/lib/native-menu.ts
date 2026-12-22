import type { LogicalPosition } from "@tauri-apps/api/dpi";
import type {
	CheckMenuItemOptions,
	MenuItemOptions,
	PredefinedMenuItemOptions,
	SubmenuOptions,
} from "@tauri-apps/api/menu";
import { flattened } from "./display-text.js";
import { reportErrorToast } from "./error-report.js";

/** One entry that does something. With `checked` it draws the mark's column. */
export interface MenuAction {
	readonly text: string;
	readonly enabled?: boolean;
	readonly checked?: boolean;
	readonly action: () => unknown;
}

export interface MenuFold {
	readonly text: string;
	readonly groups: readonly MenuGroup[];
}

/** An entry the system names and acts on itself. */
export interface SystemEntry {
	readonly system: "Copy";
}

export type MenuEntry = MenuAction | MenuFold | SystemEntry;

/** Entries that belong together. A line divides one group from the next. */
export type MenuGroup = readonly MenuEntry[];

type NativeEntry =
	| CheckMenuItemOptions
	| MenuItemOptions
	| PredefinedMenuItemOptions
	| SubmenuOptions;

/**
 * Opens `groups` as a native context menu, at the pointer or at `at`, and
 * settles once it has closed. A group with no entry draws nothing.
 *
 * The menu crosses to the native side whole, in one call, and is freed whole
 * once it closes. The menu API loads on the first menu rather than with the
 * window.
 */
export async function popupMenu(
	groups: readonly MenuGroup[],
	at?: LogicalPosition,
): Promise<void> {
	const { Menu } = await import("@tauri-apps/api/menu");
	const menu = await Menu.new({ items: nativeEntries(groups) });
	try {
		await menu.popup(at);
	} finally {
		await menu.close();
	}
}

function nativeEntries(groups: readonly MenuGroup[]): NativeEntry[] {
	return groups
		.filter((group) => group.length > 0)
		.flatMap((group, index) => [
			...(index > 0 ? [{ item: "Separator" } as const] : []),
			...group.map(nativeEntry),
		]);
}

/**
 * A label names refs, remotes and paths the repository supplies, and AppKit lays
 * out the bidi overrides and line separators git allows in them, so it could read
 * as a different ref than the one its action touches. It is flattened whole,
 * because cutting it could drop the remote it names.
 */
function nativeEntry(entry: MenuEntry): NativeEntry {
	if ("system" in entry) return { item: entry.system };

	const text = flattened(entry.text);
	if ("groups" in entry) return { text, items: nativeEntries(entry.groups) };

	const { enabled = true, checked } = entry;
	const action = () => run(entry);

	return checked === undefined
		? { text, enabled, action }
		: { text, enabled, checked, action };
}

/** AppKit drops whatever an action answers, so one that fails is reported here. */
async function run({ text, action }: MenuAction): Promise<void> {
	try {
		await action();
	} catch (e) {
		reportErrorToast(e, `${text.replace(/\.+$/, "")} failed`);
	}
}
