import { Signal } from "./drive-signal.js";
import type { WaitLimit } from "./drive-wait-limit.js";

export interface RecordedItem {
	readonly label: string;
	readonly enabled: boolean;
	readonly submenu: readonly RecordedItem[] | null;
	readonly action: ((id: string) => void) | null;
}

export interface ShownItem {
	readonly label: string;
	readonly enabled: boolean;
	readonly submenu?: readonly ShownItem[];
}

export function shownAs(menu: readonly RecordedItem[]): ShownItem[] {
	return menu.map((item) =>
		item.submenu
			? {
					label: item.label,
					enabled: item.enabled,
					submenu: shownAs(item.submenu),
				}
			: { label: item.label, enabled: item.enabled },
	);
}

export function itemAt(
	menu: readonly RecordedItem[],
	path: readonly string[],
	within = "",
): RecordedItem {
	const [label, ...rest] = path;
	if (label === undefined) throw new Error("name the menu item to choose");

	const item = menu.find((candidate) => candidate.label === label);
	if (!item) {
		const where = within ? ` in ${within}` : "";
		throw new Error(`no menu item labelled "${label}" is showing${where}`);
	}

	if (!item.enabled) {
		throw new Error(`the menu item labelled "${label}" is disabled`);
	}

	if (rest.length === 0) {
		if (item.submenu) {
			throw new Error(`"${label}" opens a submenu; name one of its items too`);
		}

		return item;
	}

	if (!item.submenu) {
		throw new Error(`"${label}" has no submenu to find "${rest[0]}" in`);
	}

	return itemAt(item.submenu, rest, label);
}

export class ShowingMenu {
	#items: readonly RecordedItem[] | null = null;
	readonly #recorded: Signal;

	constructor(limit: WaitLimit) {
		this.#recorded = new Signal(limit);
	}

	record(items: readonly RecordedItem[]): void {
		this.#items = items;
		this.#recorded.release();
	}

	close(): void {
		this.#items = null;
	}

	async next(): Promise<readonly RecordedItem[]> {
		while (!this.#items) {
			await this.#recorded.next("context menu");
		}
		return this.#items;
	}
}
