import { type DetectionEntry, detectionEntries } from "./blame-options.js";
import { fileMenuPosition } from "./file-menu.js";
import type { Detection } from "./line-author.js";
import {
	type CheckMenuItem,
	nativeMenu,
	type PredefinedMenuItem,
	type Submenu,
} from "./native-menu.js";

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

type Item = CheckMenuItem | PredefinedMenuItem | Submenu;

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
	const api = await nativeMenu();
	const made: Item[] = [];
	const make = async <T extends Item>(item: Promise<T>): Promise<T> => {
		const ready = await item;
		made.push(ready);
		return ready;
	};
	const check = (entry: DetectionEntry, onchange: BlameChoices["onchange"]) =>
		make(
			api.CheckMenuItem.new({
				text: entry.text,
				checked: entry.checked,
				enabled: entry.enabled,
				action: () => onchange(entry.chosen),
			}),
		);

	try {
		const items: Item[] = [];
		for (const toggle of toggles)
			items.push(
				await make(
					api.CheckMenuItem.new({
						text: toggle.text,
						checked: toggle.checked,
						enabled: toggle.enabled,
						action: () => toggle.change(!toggle.checked),
					}),
				),
			);

		if (blame !== null) {
			const options: Item[] = [];
			for (const entry of detectionEntries(blame.detection))
				options.push(await check(entry, blame.onchange));

			items.push(
				await make(api.PredefinedMenuItem.new({ item: "Separator" })),
				await make(api.Submenu.new({ text: BLAME_OPTIONS, items: options })),
			);
		}

		const menu = await api.Menu.new({ items });
		try {
			await menu.popup(fileMenuPosition(anchor));
		} finally {
			await menu.close();
		}
	} finally {
		await Promise.all(made.map((item) => item.close()));
	}
}
