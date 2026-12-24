import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { type ComponentProps, flushSync } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import TabBar from "../../components/tabs/TabBar.svelte";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import type { TabStrip } from "../../lib/tabs/tab-strip.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import { clockContext } from "./clock-context.js";
import { repliesShown } from "./replies-shown.js";
import { recordReveals, restoreReveals } from "./reveal-recorder.js";

type StripProps = Partial<ComponentProps<typeof TabBar>> & {
	readonly tabs: readonly TabInfo[];
};

/** A tab on the repository at `/path/to/<name>`, whose id is its name. */
export function aTab(name: string, overrides: Partial<TabInfo> = {}): TabInfo {
	return {
		id: name,
		repoPath: `/path/to/${name}`,
		repoName: name,
		...overrides,
	};
}

/** The strip of tabs in the window's title bar, and what it asked for. The
 *  first tab is selected unless a test says otherwise. No try at reaching a
 *  machine ends by itself. */
export class ShownTabStrip {
	readonly activated: string[] = [];
	readonly closed: { readonly id: string; readonly forced: boolean }[] = [];
	readonly middleClosed: string[] = [];
	readonly menus: string[] = [];
	readonly arranged: TabStrip<TabInfo>[] = [];
	readonly folded: string[] = [];
	readonly ungrouped: string[] = [];
	newTabs = 0;
	readonly #revealed = recordReveals();
	readonly clock = new FakeScheduler();
	readonly #connections = new MachineConnections(
		this.clock,
		() => new Promise(() => {}),
	);
	readonly #view;

	private constructor(props: StripProps) {
		onTestFinished(restoreReveals);
		this.#view = render(TabBar, {
			props: {
				activeTabId: props.tabs[0].id,
				editing: null,
				groups: [],
				closed: [],
				machines: [],
				isDirty: () => false,
				onactivate: (id) => this.activated.push(id),
				onclose: (id, forced) => this.closed.push({ id, forced }),
				onnew: () => {
					this.newTabs += 1;
				},
				oncontextmenu: (id) => this.menus.push(id),
				onauxclose: (id) => this.middleClosed.push(id),
				onarrange: (strip) => this.arranged.push(strip),
				onungroup: (id) => this.ungrouped.push(id),
				onfold: (id) => this.folded.push(id),
				onclosegroup: () => {},
				onreopen: () => {},
				onclosedmenu: () => {},
				...props,
			},
			context: new Map<symbol, unknown>([
				...clockContext(this.clock),
				[MACHINE_CONNECTIONS, this.#connections],
			]),
		});
	}

	static async show(props: StripProps): Promise<ShownTabStrip> {
		const strip = new ShownTabStrip(props);
		await repliesShown();
		return strip;
	}

	/** The element that holds the tabs and scrolls them. */
	get list(): HTMLElement {
		return screen.getByRole("tablist", { name: "Repository tabs" });
	}

	/** The order of the tabs in each arrangement the strip asked for. */
	get arrangedOrders(): string[][] {
		return this.arranged.map(({ tabs }) => tabs.map(({ id }) => id));
	}

	async given(props: Partial<StripProps>): Promise<void> {
		await this.#view.rerender(props);
		await repliesShown();
	}

	/** The elements `act` brings into view. */
	async revealedBy(act: () => unknown): Promise<readonly Element[]> {
		const before = this.#revealed.length;
		await act();
		return this.#revealed.slice(before);
	}

	/** Takes `machine` off the network. */
	lose(machine: string, { needsAChange = false } = {}): void {
		this.#connections.heard({
			machine,
			connected: false,
			reason: "it could not be reached",
			needs_a_change: needsAChange,
		});
		flushSync();
	}

	/** Asks for a try at reaching `machine`. */
	retry(machine: string): void {
		this.#connections.retry(machine);
		flushSync();
	}
}

export function tabNamed(name: string | RegExp): HTMLElement {
	return screen.getByRole("tab", { name });
}

/** The tab with the close button and the dot beside it. */
export function itemOf(name: string | RegExp): HTMLElement {
	const item = tabNamed(name).closest<HTMLElement>(".tab-item");
	if (!item) throw new Error(`no tab item around the tab named ${name}`);

	return item;
}

export function closeOf(name: string): HTMLElement {
	return within(itemOf(name)).getByRole("button", { name: "Close tab" });
}

/** The chip that heads the group `name`. */
export function chipOf(name: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${name},`) });
}

/** What each tab reads, in the strip's order. */
export function tabTexts(): string[] {
	return screen.getAllByRole("tab").map(textOf);
}

export function textOf(element: HTMLElement): string {
	return element.textContent?.trim().replace(/\s+/g, " ") ?? "";
}

/** Clicks `element` with a button other than the primary one, and says whether
 *  the webview's own action for it still runs. */
export function auxClick(
	element: HTMLElement,
	button: number,
): Promise<boolean> {
	return fireEvent(
		element,
		new MouseEvent("auxclick", { button, bubbles: true, cancelable: true }),
	);
}
