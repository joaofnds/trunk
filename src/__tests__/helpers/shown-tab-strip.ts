import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import TabBar from "../../components/tabs/TabBar.svelte";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import type { TabInfo } from "../../lib/tabs/tab-info.js";
import type { TabStrip } from "../../lib/tabs/tab-strip.js";
import { clockContext } from "./clock-context.js";
import { FakeWindowTabs, type GivenTabs } from "./fake-window-tabs.svelte.js";
import { repliesShown } from "./replies-shown.js";
import { recordReveals, restoreReveals } from "./reveal-recorder.js";

type GivenStrip = Partial<GivenTabs> & Pick<GivenTabs, "tabs">;

export function aTab(name: string, overrides: Partial<TabInfo> = {}): TabInfo {
	return {
		id: name,
		repoPath: `/path/to/${name}`,
		repoName: name,
		...overrides,
	};
}

export class ShownTabStrip {
	readonly menus: string[] = [];
	readonly #tabs: FakeWindowTabs;
	readonly #revealed = recordReveals();
	readonly clock = new FakeScheduler();
	readonly #connections = new MachineConnections(
		this.clock,
		() => new Promise(() => {}),
	);

	private constructor(given: GivenStrip) {
		onTestFinished(restoreReveals);
		this.#tabs = new FakeWindowTabs({
			activeTabId: given.tabs[0].id,
			editing: null,
			groups: [],
			closed: [],
			machines: [],
			isDirty: () => false,
			...given,
		});
		render(TabBar, {
			props: {
				tabs: this.#tabs,
				oncontextmenu: (id) => this.menus.push(id),
				onclosedmenu: () => {},
			},
			context: new Map<symbol, unknown>([
				...clockContext(this.clock),
				[MACHINE_CONNECTIONS, this.#connections],
			]),
		});
	}

	static async show(given: GivenStrip): Promise<ShownTabStrip> {
		const strip = new ShownTabStrip(given);
		await repliesShown();
		return strip;
	}

	get list(): HTMLElement {
		return screen.getByRole("tablist", { name: "Repository tabs" });
	}

	get activated(): readonly string[] {
		return this.#tabs.activated;
	}

	get closed(): FakeWindowTabs["closed"] {
		return this.#tabs.closed;
	}

	get arranged(): readonly TabStrip<TabInfo>[] {
		return this.#tabs.arranged;
	}

	get folded(): readonly string[] {
		return this.#tabs.folded;
	}

	get ungrouped(): readonly string[] {
		return this.#tabs.ungrouped;
	}

	get newTabs(): number {
		return this.#tabs.added;
	}

	get arrangedOrders(): string[][] {
		return this.arranged.map(({ tabs }) => tabs.map(({ id }) => id));
	}

	async given(changed: Partial<GivenTabs>): Promise<void> {
		this.#tabs.give(changed);
		await repliesShown();
	}

	async revealedBy(act: () => unknown): Promise<readonly Element[]> {
		const before = this.#revealed.length;
		await act();
		return this.#revealed.slice(before);
	}

	lose(machine: string, { needsAChange = false } = {}): void {
		this.#connections.heard({
			machine,
			connected: false,
			reason: "it could not be reached",
			needs_a_change: needsAChange,
		});
		flushSync();
	}

	retry(machine: string): void {
		this.#connections.retry(machine);
		flushSync();
	}
}

export function tabNamed(name: string | RegExp): HTMLElement {
	return screen.getByRole("tab", { name });
}

export function itemOf(name: string | RegExp): HTMLElement {
	const item = tabNamed(name).closest<HTMLElement>(".tab-item");
	if (!item) throw new Error(`no tab item around the tab named ${name}`);

	return item;
}

export function closeOf(name: string): HTMLElement {
	return within(itemOf(name)).getByRole("button", { name: "Close tab" });
}

export function chipOf(name: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${name},`) });
}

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
