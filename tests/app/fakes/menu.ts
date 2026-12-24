import { type TauriFake, UnknownFakeCommand } from "./index.js";

const CHANNEL_PREFIX = "__CHANNEL__:";

/**
 * The callback half of the transport seam. A menu item's action is not a
 * function the plugin holds onto: `@tauri-apps/api/menu` replaces it with a
 * `Channel`, so firing an item means dispatching a `{index, message}` envelope
 * to the callback that channel registered. A Fake that stores the function and
 * calls it fires nothing the application can see.
 */
interface CallbackDispatch {
	runCallback(id: number, payload: unknown): void;
}

/** One item of the menu on screen, as the user reads it. */
export interface MenuEntry {
	readonly label: string;
	readonly enabled: boolean;
}

interface OpenMenu {
	readonly items: readonly MenuItem[];
	readonly groups: readonly (readonly string[])[];
}

const NO_MENU: OpenMenu = { items: [], groups: [] };

interface MenuItem {
	readonly id: string;
	readonly text: string;
	readonly enabled: boolean;
	readonly checked: boolean | undefined;
	readonly channel: number | null;
	readonly submenu: readonly MenuItem[];
}

/** An entry of a menu as it crosses to the plugin. */
interface WireEntry {
	readonly text?: string;
	readonly item?: string;
	readonly enabled?: boolean;
	readonly checked?: boolean;
	readonly handler?: unknown;
	readonly items?: readonly WireEntry[];
}

/**
 * The native context menu, which never enters the DOM. Everything the menu API
 * reports is plugin state rather than JavaScript state — `isEnabled()` is an
 * `invoke`, not a field — so answering the plugin is what makes "choose the
 * item labelled Interactive Rebase..." a gesture a test can make.
 */
export class FakeMenu implements TauriFake {
	readonly plugin = "menu";
	private readonly resources = new Map<number, OpenMenu>();
	private readonly sent = new Map<number, number>();
	private nextRid = 1;
	private popups = 0;
	private showing = NO_MENU;
	private place: unknown = null;
	readonly resourceHandles: TauriFake = {
		plugin: "resources",
		answer: (command, args) => {
			if (command !== "close") {
				throw new UnknownFakeCommand("resources", command);
			}
			if (!this.resources.delete(Number(args.rid))) {
				throw new Error("Unknown menu resource");
			}
		},
		reset: () => this.reset(),
	};

	constructor(private readonly callbacks: CallbackDispatch) {}

	/** Every item of the menu the application popped up, separators dropped, or
	 *  an empty list while no menu is showing. */
	items(): MenuEntry[] {
		return this.showing.items.map((item) => ({
			label: item.text,
			enabled: item.enabled,
		}));
	}

	/** The labels of the menu on screen, as the lines between them divide it. The
	 *  system's own entries read as the names it knows them by. */
	groups(): readonly (readonly string[])[] {
		return this.showing.groups;
	}

	/** Whether the menu on screen has an item labelled `label`, in a submenu or
	 *  out of one. */
	offers(label: string): boolean {
		return this.find(label) !== undefined;
	}

	/** The labels in the submenu labelled `label`. */
	within(label: string): readonly string[] {
		return this.find(label)?.submenu.map((entry) => entry.text) ?? [];
	}

	/** Whether every menu opened was freed once it closed. */
	get allFreed(): boolean {
		return this.resources.size === 0;
	}

	/** How many menus have opened. */
	get openedCount(): number {
		return this.popups;
	}

	/** Where the menu on screen opened, or null for one at the pointer. */
	get openedAt(): unknown {
		return this.place;
	}

	checked(label: string): boolean | undefined {
		return this.find(label)?.checked;
	}

	/** Picks an item the way a user does: by the label they read on it, in a
	 *  submenu or out of one. */
	choose(label: string): void {
		const item = this.find(label);

		if (!item) {
			throw new Error(
				`no menu item labelled "${label}"; showing ${this.labels()}`,
			);
		}
		if (!item.enabled) {
			throw new Error(`the menu item labelled "${label}" is disabled`);
		}
		if (item.channel === null) {
			throw new Error(`the menu item labelled "${label}" carries no action`);
		}

		this.showing = NO_MENU;
		this.send(item.channel, item.id);
	}

	/** The plugin numbers what it sends down each channel from zero, and the
	 *  channel holds back anything that arrives out of order. */
	private send(channel: number, message: string): void {
		const index = this.sent.get(channel) ?? 0;
		this.sent.set(channel, index + 1);
		this.callbacks.runCallback(channel, { index, message });
	}

	/** Closes the menu on screen without choosing, as a click outside it does. */
	dismiss(): void {
		this.showing = NO_MENU;
	}

	reset(): void {
		this.resources.clear();
		this.sent.clear();
		this.nextRid = 1;
		this.popups = 0;
		this.showing = NO_MENU;
		this.place = null;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		if (command === "new") return this.create(onTheWire(args));
		if (command === "popup") {
			this.popups++;
			this.showing = this.resources.get(Number(args.rid)) ?? NO_MENU;
			this.place = onTheWire(args).at ?? null;
			return null;
		}

		throw new UnknownFakeCommand(this.plugin, command);
	}

	private create(wire: Record<string, unknown>): [number, string] {
		const options = (wire.options ?? {}) as { items?: readonly WireEntry[] };
		const rid = this.nextRid++;
		const entries = options.items ?? [];
		this.resources.set(rid, {
			items: menuItems(entries, `menu-${rid}`),
			groups: menuGroups(entries),
		});

		return [rid, `menu-${rid}`];
	}

	private find(label: string): MenuItem | undefined {
		return this.showing.items
			.flatMap((entry) => [entry, ...entry.submenu])
			.find((entry) => entry.text === label);
	}

	private labels(): string {
		const labels = this.items().map((entry) => entry.label);
		return labels.length === 0 ? "no menu" : labels.join(", ");
	}
}

function menuGroups(entries: readonly WireEntry[]): string[][] {
	const groups: string[][] = [[]];
	for (const entry of entries) {
		if (entry.item === "Separator") groups.push([]);
		else groups.at(-1)?.push(entry.text ?? entry.item ?? "");
	}

	return groups;
}

function menuItems(entries: readonly WireEntry[], menu: string): MenuItem[] {
	return entries
		.filter((entry) => entry.item === undefined)
		.map((entry, index) => ({
			id: `${menu}-item-${index}`,
			text: entry.text ?? "",
			enabled: entry.enabled !== false,
			checked: entry.checked,
			channel: channelId(entry.handler),
			submenu: menuItems(entry.items ?? [], `${menu}-item-${index}`),
		}));
}

/**
 * What the plugin would receive over the IPC boundary. The seam hands a Fake the
 * argument object itself, so a `Channel` arrives live; serializing it here is
 * what turns it into the `__CHANNEL__:<id>` reference the plugin is written
 * against.
 */
function onTheWire(args: Record<string, unknown>): Record<string, unknown> {
	return JSON.parse(JSON.stringify(args)) as Record<string, unknown>;
}

function channelId(handler: unknown): number | null {
	if (typeof handler !== "string") return null;
	if (!handler.startsWith(CHANNEL_PREFIX)) return null;

	return Number(handler.slice(CHANNEL_PREFIX.length));
}
