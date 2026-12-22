/**
 * The native menu API, loaded on the first menu rather than with the window.
 * Labels name refs, remotes and paths the repository supplies, and AppKit lays
 * out the bidi overrides and line separators git allows in them, so a label could
 * read as a different ref than the one its action touches. Every label passes
 * through `flattened` here, whole, because cutting it could drop the remote it
 * names.
 *
 * AppKit drops whatever an item's action answers, so an action that fails is
 * reported here, and one that returns its promise needs no catch of its own.
 */

import type {
	CheckMenuItemOptions,
	MenuItemOptions,
	SubmenuOptions,
} from "@tauri-apps/api/menu";
import { flattened } from "./display-text.js";
import { reportErrorToast } from "./error-report.js";

export type {
	CheckMenuItem,
	MenuItem,
	PredefinedMenuItem,
	Submenu,
} from "@tauri-apps/api/menu";

type Acting<Options> = Omit<Options, "action"> & {
	action?: (id: string) => void | Promise<void>;
};

function safely<Options extends { text: string }>(options: Acting<Options>) {
	const { action, text } = options;
	const label = { ...options, text: flattened(text) };
	if (action === undefined) return label;

	return {
		...label,
		action: async (id: string) => {
			try {
				await action(id);
			} catch (e) {
				reportErrorToast(e, `${text.replace(/\.+$/, "")} failed`);
			}
		},
	};
}

export async function nativeMenu() {
	const api = await import("@tauri-apps/api/menu");

	return {
		get Menu() {
			return api.Menu;
		},
		get PredefinedMenuItem() {
			return api.PredefinedMenuItem;
		},
		MenuItem: {
			new: (options: Acting<MenuItemOptions>) =>
				api.MenuItem.new(safely(options)),
		},
		CheckMenuItem: {
			new: (options: Acting<CheckMenuItemOptions>) =>
				api.CheckMenuItem.new(safely(options)),
		},
		Submenu: {
			new: (options: SubmenuOptions) =>
				api.Submenu.new({ ...options, text: flattened(options.text) }),
		},
	};
}
