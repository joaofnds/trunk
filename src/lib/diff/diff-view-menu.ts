import type { Detection } from "../command-arguments.js";
import { fileMenuPosition } from "../files/file-menu.js";
import { detectionEntries } from "../history/blame-options.js";
import { type MenuGroup, popupMenu } from "../native-menu.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";

/** A way of showing the diff that the More menu turns on and off. */
export interface ViewToggle {
	readonly text: string;
	readonly checked: boolean;
	readonly enabled: boolean;
	readonly change: (on: boolean) => void;
}

type ToggledSettings = Pick<
	DiffPreferences,
	| "wordWrap"
	| "showInvisibles"
	| "ignoreWhitespace"
	| "changeWordWrap"
	| "changeShowInvisibles"
	| "changeIgnoreWhitespace"
>;

/** Which of the settings the view on screen can follow. */
export interface ViewAbilities {
	/** Wrapped rows need a font whose every glyph is as wide as the next. */
	readonly wraps: boolean;
	/** Rendered Markdown draws no invisible characters. */
	readonly drawsInvisibles: boolean;
}

/** The toggles the More menu offers, each at its setting's current state. */
export function viewToggles(
	settings: ToggledSettings,
	{ wraps, drawsInvisibles }: ViewAbilities,
): ViewToggle[] {
	return [
		{
			text: "Wrap lines",
			checked: settings.wordWrap && wraps,
			enabled: wraps,
			change: (on) => settings.changeWordWrap(on),
		},
		{
			text: "Show invisible characters",
			checked: settings.showInvisibles,
			enabled: drawsInvisibles,
			change: (on) => settings.changeShowInvisibles(on),
		},
		{
			text: "Ignore whitespace changes",
			checked: settings.ignoreWhitespace,
			enabled: true,
			change: (on) => settings.changeIgnoreWhitespace(on),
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
