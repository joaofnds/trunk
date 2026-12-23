import { type TauriFake, UnknownFakeCommand } from "./index.js";

const CHANNEL_PREFIX = "__CHANNEL__:";

/**
 * The callback half of the transport seam. A menu item's action is not a
 * function the plugin holds onto: `@tauri-apps/api/menu` replaces it with a
 * `Channel`, so firing an item means dispatching a `{index, message}` envelope
 * to the callback that channel registered. A Fake that stores the function and
 * calls it fires nothing the application can see.
 */
export interface CallbackDispatch {
	runCallback(id: number, payload: unknown): void;
}

/** One item of the menu on screen, as the user reads it. */
export interface MenuEntry {
	readonly label: string;
	readonly enabled: boolean;
}

interface OpenMenu {
	readonly items: readonly MenuItem[];
}

interface MenuItem {
	readonly id: string;
	readonly text: string;
	readonly enabled: boolean;
	readonly checked: boolean | undefined;
	readonly channel: number | null;
	readonly submenu: readonly MenuItem[];
	fired: number;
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
	private nextRid = 1;
	private showing: readonly MenuItem[] = [];
	private place: unknown = null;
	readonly resourceHandles: TauriFake = {
		plugin: "resources",
		answer: (command, args) => {
			if (command !== "close")
				throw new UnknownFakeCommand("resources", command);
			if (!this.resources.delete(Number(args.rid)))
				throw new Error("Unknown menu resource");
		},
		reset: () => this.reset(),
	};

	constructor(private readonly callbacks: CallbackDispatch) {}

	/** Every item of the menu the application popped up, separators dropped, or
	 *  an empty list while no menu is showing. */
	items(): MenuEntry[] {
		return this.showing.map((item) => ({
			label: item.text,
			enabled: item.enabled,
		}));
	}

	/** Where the menu on screen opened, or null for one at the pointer. */
	get openedAt(): unknown {
		return this.place;
	}

	checked(label: string): boolean | undefined {
		return this.showing.find((item) => item.text === label)?.checked;
	}

	/** Picks an item the way a user does: by the label they read on it, in a
	 *  submenu or out of one. */
	choose(label: string): void {
		const item = this.showing
			.flatMap((entry) => [entry, ...entry.submenu])
			.find((entry) => entry.text === label);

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

		this.showing = [];
		this.callbacks.runCallback(item.channel, {
			index: item.fired++,
			message: item.id,
		});
	}

	/** Closes the menu on screen without choosing, as a click outside it does. */
	dismiss(): void {
		this.showing = [];
	}

	reset(): void {
		this.resources.clear();
		this.nextRid = 1;
		this.showing = [];
		this.place = null;
	}

	answer(command: string, args: Record<string, unknown>): unknown {
		if (command === "new") return this.create(onTheWire(args));
		if (command === "popup") {
			this.showing = this.resources.get(Number(args.rid))?.items ?? [];
			this.place = onTheWire(args).at ?? null;
			return null;
		}

		throw new UnknownFakeCommand(this.plugin, command);
	}

	private create(wire: Record<string, unknown>): [number, string] {
		const options = (wire.options ?? {}) as { items?: WireEntry[] };
		const rid = this.nextRid++;
		const items = menuItems(options.items ?? [], `menu-${rid}`);
		this.resources.set(rid, { items });

		return [rid, `menu-${rid}`];
	}

	private labels(): string {
		const labels = this.items().map((entry) => entry.label);
		return labels.length === 0 ? "no menu" : labels.join(", ");
	}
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
			fired: 0,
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
