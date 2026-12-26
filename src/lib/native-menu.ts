import { LogicalPosition } from "@tauri-apps/api/dpi";
import type {
	CheckMenuItemOptions,
	MenuItemOptions,
	PredefinedMenuItemOptions,
	SubmenuOptions,
} from "@tauri-apps/api/menu";
import { flattened } from "./display-text.js";
import { reportErrorToast } from "./error-report.js";
import { pageZoom } from "./page-zoom.js";

/** One entry that does something. With `checked` it draws the mark's column. */
export interface MenuAction {
	readonly text: string;
	readonly enabled?: boolean;
	readonly checked?: boolean;
	readonly action: () => unknown;
}

interface MenuFold {
	readonly text: string;
	readonly groups: readonly MenuGroup[];
}

interface SystemEntry {
	readonly system: "Copy";
}

export type MenuEntry = MenuAction | MenuFold | SystemEntry;

export type MenuGroup = readonly MenuEntry[];

/** The right-click that asked for a menu, or the box of the control it hangs from. */
export type MenuOpener = MouseEvent | DOMRect;

type NativeEntry =
	| CheckMenuItemOptions
	| MenuItemOptions
	| PredefinedMenuItemOptions
	| SubmenuOptions;

/**
 * Opens `groups` as a native context menu, at the click or under the control that
 * asked for it, and settles once it has closed. A group with no entry draws nothing.
 *
 * The menu crosses to the native side whole, in one call, and is freed whole
 * once it closes. The menu API loads on the first menu rather than with the
 * window.
 */
export async function popupMenu(
	groups: readonly MenuGroup[],
	opener: MenuOpener,
): Promise<void> {
	const menus = await import("@tauri-apps/api/menu");
	const menu = await menus.Menu.new({ items: nativeEntries(groups) });
	try {
		await menu.popup(placeOf(opener));
	} finally {
		await menu.close();
	}
}

/** The page measures in CSS pixels and the window in units the zoom leaves alone. */
function placeOf(opener: MenuOpener): LogicalPosition {
	const zoom = pageZoom();
	const [x, y] =
		opener instanceof MouseEvent
			? [opener.clientX, opener.clientY]
			: [opener.left, opener.bottom];

	return new LogicalPosition(x * zoom, y * zoom);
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
