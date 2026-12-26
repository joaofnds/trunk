import { fireEvent, render } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import TabBar from "../../../components/tabs/TabBar.svelte";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../../lib/machines/machine-connections.svelte.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import type { TabStrip } from "../../../lib/tabs/tab-strip.js";
import { clockContext } from "../clock-context.js";
import { repliesShown } from "../replies-shown.js";
import { recordReveals } from "../reveal-recorder.js";
import { tabStrip } from "../tab-strip-parts.js";
import { FakeWindowTabs, type GivenTabs } from "./fake-window-tabs.svelte.js";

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
		return tabStrip();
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
