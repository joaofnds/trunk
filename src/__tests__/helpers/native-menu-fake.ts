/**
 * The native context menus the app opens, which never enter the DOM. It stands
 * in for `@tauri-apps/api/menu` in a test that mocks that module with this one,
 * which reads and chooses from the menu opened last by the labels a user reads.
 */

interface NativeEntry {
	readonly text?: string;
	readonly item?: string;
	readonly enabled?: boolean;
	readonly checked?: boolean;
	readonly action?: (id: string) => unknown;
	readonly items?: readonly NativeEntry[];
}

/** One entry as the user reads it, with the entries of a fold inside it. */
export interface OfferedEntry {
	readonly text: string;
	readonly enabled: boolean;
	readonly checked?: boolean;
	readonly entries?: readonly OfferedEntry[];
}

interface OpenedMenu {
	readonly entries: readonly NativeEntry[];
	readonly at: unknown;
	closed: boolean;
}

export class NativeMenus {
	#opened: OpenedMenu[] = [];

	/** Forgets every menu opened so far. */
	reset(): void {
		this.#opened = [];
	}

	get openedCount(): number {
		return this.#opened.length;
	}

	/** Where the last menu opened, or undefined for one at the pointer. */
	get openedAt(): unknown {
		return this.#last().at;
	}

	/** Whether every menu opened was freed once it closed. */
	get allFreed(): boolean {
		return this.#opened.every((menu) => menu.closed);
	}

	/** The groups of the last menu, as the lines between them divide it. The
	 *  system's own entries read as the names it knows them by. */
	groups(): string[][] {
		const groups: string[][] = [[]];
		for (const entry of this.#last().entries) {
			if (entry.item === "Separator") groups.push([]);
			else groups.at(-1)?.push(entry.text ?? entry.item ?? "");
		}

		return groups;
	}

	/** The label of each entry of the last menu, or none while no menu opened. */
	labels(): string[] {
		return this.#opened.length === 0 ? [] : this.groups().flat();
	}

	/** The last menu's entry labelled `text`, in a fold or out of one. */
	entry(text: string): OfferedEntry {
		return offered(this.#find(text));
	}

	entries(): OfferedEntry[] {
		return this.#last().entries.filter(isNamed).map(offered);
	}

	/** Picks an entry by its label, and settles once what it does is over. */
	async choose(text: string): Promise<void> {
		await this.#act(text);
	}

	/** Picks an entry by its label as a click does, which waits for nothing. */
	press(text: string): void {
		void this.#act(text);
	}

	#act(text: string): unknown {
		const { action, enabled } = this.#find(text);
		if (enabled === false)
			throw new Error(`the menu entry "${text}" is disabled`);
		if (action === undefined)
			throw new Error(`the menu entry "${text}" does nothing`);

		return action(text);
	}

	open(entries: readonly NativeEntry[]) {
		return {
			popup: async (at?: unknown) => {
				this.#opened.push({ entries, at, closed: false });
			},
			close: async () => {
				const menu = this.#opened.find((menu) => menu.entries === entries);
				if (menu) menu.closed = true;
			},
		};
	}

	#last(): OpenedMenu {
		const menu = this.#opened.at(-1);
		if (menu === undefined) throw new Error("no native menu has opened");

		return menu;
	}

	#find(text: string): NativeEntry {
		const found = flat(this.#last().entries).find(
			(entry) => entry.text === text,
		);
		if (found === undefined)
			throw new Error(
				`the menu offers no "${text}"; it offers ${this.labels().join(", ")}`,
			);

		return found;
	}
}

function isNamed(entry: NativeEntry): boolean {
	return entry.text !== undefined;
}

function offered(entry: NativeEntry): OfferedEntry {
	return {
		text: entry.text ?? "",
		enabled: entry.enabled ?? true,
		...(entry.checked === undefined ? {} : { checked: entry.checked }),
		...(entry.items === undefined
			? {}
			: { entries: entry.items.filter(isNamed).map(offered) }),
	};
}

function flat(entries: readonly NativeEntry[]): NativeEntry[] {
	return entries.flatMap((entry) => [entry, ...flat(entry.items ?? [])]);
}

export const nativeMenus = new NativeMenus();

/** What `@tauri-apps/api/menu` exports to the app. */
export const Menu = {
	new: async ({ items }: { items: readonly NativeEntry[] }) =>
		nativeMenus.open(items),
};
