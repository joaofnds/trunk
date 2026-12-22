import { detectionEntries } from "./blame-options.js";
import type { Detection } from "./command-arguments.js";
import { fileMenuPosition } from "./file-menu.js";
import { type MenuGroup, popupMenu } from "./native-menu.js";

/** A way of showing the diff that the More menu turns on and off. */
export interface ViewToggle {
	readonly text: string;
	readonly checked: boolean;
	readonly enabled: boolean;
	readonly change: (on: boolean) => void;
}

/** How the diff shows its lines, and which of those ways it can show them in. */
export interface DiffView {
	readonly wordWrap: boolean;
	/** Wrapped rows need a font whose every glyph is as wide as the next. */
	readonly wrapAvailable: boolean;
	readonly showInvisibles: boolean;
	/** Rendered Markdown draws no invisible characters. */
	readonly invisiblesAvailable: boolean;
	readonly ignoreWhitespace: boolean;
	onwordwrapchange(wrap: boolean): void;
	onshowinvisibleschange(show: boolean): void;
	onignorewhitespacechange(ignore: boolean): void;
}

/** The toggles the More menu offers for `view`, each at its current state. */
export function viewToggles(view: DiffView): ViewToggle[] {
	return [
		{
			text: "Wrap lines",
			checked: view.wordWrap && view.wrapAvailable,
			enabled: view.wrapAvailable,
			change: (on) => view.onwordwrapchange(on),
		},
		{
			text: "Show invisible characters",
			checked: view.showInvisibles,
			enabled: view.invisiblesAvailable,
			change: (on) => view.onshowinvisibleschange(on),
		},
		{
			text: "Ignore whitespace changes",
			checked: view.ignoreWhitespace,
			enabled: true,
			change: (on) => view.onignorewhitespacechange(on),
		},
	];
}

/** The blame options the More menu offers, where the diff can blame. */
export interface BlameChoices {
	readonly detection: Detection;
	readonly onchange: (chosen: Detection) => void;
}

const BLAME_OPTIONS = "Blame options";

/** Shows the More menu below `anchor`: the view's toggles, then the blame
 *  options in a submenu of their own where `blame` offers them. */
export async function showDiffViewMenu({
	anchor,
	toggles,
	blame,
}: {
	anchor: DOMRect;
	toggles: readonly ViewToggle[];
	blame: BlameChoices | null;
}): Promise<void> {
	const view: MenuGroup = toggles.map((toggle) => ({
		text: toggle.text,
		checked: toggle.checked,
		enabled: toggle.enabled,
		action: () => toggle.change(!toggle.checked),
	}));
	const options: MenuGroup =
		blame === null
			? []
			: [{ text: BLAME_OPTIONS, groups: [detectionGroup(blame)] }];

	await popupMenu([view, options], fileMenuPosition(anchor));
}

function detectionGroup({ detection, onchange }: BlameChoices): MenuGroup {
	return detectionEntries(detection).map(
		({ text, checked, enabled, chosen }) => ({
			text,
			checked,
			enabled,
			action: () => onchange(chosen),
		}),
	);
}
