import { onMount } from "svelte";
import { openFocusedMenu } from "./focused-menu.js";
import { focusInEditable, keyChord, keyInDialog, onMac } from "./keyboard.js";
import type { PaneLayout } from "./repo/pane-layout.svelte.js";
import type { WindowZoom } from "./settings/window-zoom.svelte.js";
import type { RepositoryOpens } from "./tabs/repository-opens.svelte.js";
import type { WindowTabs } from "./tabs/window-tabs.svelte.js";

interface ShortcutsView {
	readonly tabs: WindowTabs;
	readonly opens: RepositoryOpens;
	readonly zoom: WindowZoom;
	readonly panes: PaneLayout;
	frozen(): boolean;
	openSettings(): void;
}

type Command = (view: ShortcutsView) => void;

const enlarge: Command = ({ zoom }) => zoom.enlarge();
const shrink: Command = ({ zoom }) => zoom.shrink();
const resetZoom: Command = ({ zoom }) => zoom.reset();
const toggleSidebar: Command = ({ panes }) => panes.toggleSidebar();
const toggleDetailPane: Command = ({ panes }) => panes.toggleDetailPane();
const openSettings: Command = (view) => view.openSettings();
const pickRecent: Command = ({ tabs, opens }) => {
	if (tabs.active) opens.showPicker(tabs.activeId);
};

const COMMANDS: ReadonlyMap<string, Command> = new Map([
	["Meta+t", ({ tabs }) => tabs.add()],
	["Meta+w", ({ tabs }) => tabs.close(tabs.activeId)],
	["Meta+Shift+w", ({ tabs }) => tabs.forceClose(tabs.activeId)],
	["Ctrl+Tab", ({ tabs }) => tabs.activateBeside(1)],
	["Ctrl+Shift+Tab", ({ tabs }) => tabs.activateBeside(-1)],
	["Meta+r", pickRecent],
	["Ctrl+r", pickRecent],
	["Meta+=", enlarge],
	["Meta++", enlarge],
	["Meta+Shift++", enlarge],
	["Ctrl+=", enlarge],
	["Ctrl++", enlarge],
	["Ctrl+Shift++", enlarge],
	["Meta+-", shrink],
	["Ctrl+-", shrink],
	["Meta+0", resetZoom],
	["Ctrl+0", resetZoom],
	["Meta+j", toggleSidebar],
	["Ctrl+j", toggleSidebar],
	["Meta+k", toggleDetailPane],
	["Ctrl+k", toggleDetailPane],
	["Meta+,", openSettings],
	["Ctrl+,", openSettings],
	["Shift+F10", openFocusedMenu],
	["ContextMenu", openFocusedMenu],
]);

const TAB_CHORD = /^Meta\+([1-9])$/;

/** Runs the window's own shortcuts until the component being initialised is
 *  gone. */
export function onWindowShortcuts(view: ShortcutsView): void {
	onMount(() => {
		function press(event: KeyboardEvent) {
			if (view.frozen() || event.defaultPrevented) return;

			const command = commandFor(event);
			if (!command) return;

			event.preventDefault();
			command(view);
		}
		window.addEventListener("keydown", press);

		return () => window.removeEventListener("keydown", press);
	});
}

function commandFor(event: KeyboardEvent): Command | undefined {
	const chord = keyChord(event);
	if ((event.metaKey || event.ctrlKey) && keyInDialog(event)) {
		return closesTab(chord) ? leaveOpen : undefined;
	}

	const place = TAB_CHORD.exec(chord)?.[1];
	if (place) {
		return ({ tabs }) =>
			tabs.activateAt(place === "9" ? tabs.all.length : Number(place));
	}

	if (focusInEditable(document.activeElement) && fieldTakes(chord)) {
		return undefined;
	}

	return COMMANDS.get(chord);
}

/** The keys that close a tab, which a dialog over the tab answers itself. */
function closesTab(chord: string): boolean {
	return chord === "Meta+w" || chord === "Meta+Shift+w";
}

function leaveOpen(): void {}

/** Whether a text field answers a chord itself. On macOS a Ctrl+letter chord is
 *  the field's own line editing, as Ctrl+A and Ctrl+E are. Elsewhere the menu key
 *  opens the field's own menu of cut, copy and paste. */
function fieldTakes(chord: string): boolean {
	return (
		COMMANDS.get(chord) === pickRecent ||
		COMMANDS.get(chord) === openFocusedMenu ||
		(onMac() && /^Ctrl\+[a-z]$/.test(chord))
	);
}
