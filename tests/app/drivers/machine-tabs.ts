import { basename } from "node:path";
import { fireEvent, screen, within } from "@testing-library/svelte";
import {
	type MachineMemory,
	NO_MACHINES,
} from "../../../src/lib/tabs/machine-groups.js";
import type { TabGroup } from "../../../src/lib/tabs/tab-strip.js";
import type { PersistedTab } from "../../../src/lib/tabs/tab-types.js";
import { setup } from "../harness/index.js";
import { openContextMenu } from "./dom.js";
import type { AppDriver } from "./index.js";
import { seedRepositories } from "./saved-tabs.js";
import { tabStrip } from "./tab-strip.js";

/** Seeds a repository for each name, the first on this machine and the
 *  rest on delta. Returns the saved tab of each by name, and the labels
 *  the strip draws a remote one with: its folder alone inside delta's
 *  group, whose chip names the machine, and its folder and its machine
 *  outside it. */
export async function onDelta(names: readonly string[]) {
	const app = await setup({ otherMachines: true });
	await app.settled();
	const seeded = await seedRepositories(app, names);
	const tabs = new Map<string, PersistedTab>();
	for (const [index, name] of names.entries()) {
		const tab = seeded(name);
		const repoPath =
			index === 0 ? tab.repoPath : `tailnet://delta${tab.repoPath}`;
		tabs.set(name, { ...tab, repoPath });
	}
	const tab = (name: string) => tabs.get(name) ?? seeded(name);
	const folder = (name: string) => basename(seeded(name).repoPath ?? "");
	const alone = (name: string) => `${folder(name)} delta`;
	return { app, tab, folder, alone };
}

export const deltaTabs: TabGroup = {
	id: "delta-tabs",
	name: "delta",
	color: 3,
	folded: false,
	members: ["second"],
};

export const remembered: MachineMemory = {
	...NO_MACHINES,
	groups: [{ machine: "delta", group: "delta-tabs", color: 3 }],
};

/** The tab the strip shows with this text. */
export function shownTab(label: string): HTMLElement | undefined {
	return within(tabStrip())
		.queryAllByRole("tab")
		.find((tab) => tab.textContent?.trim() === label);
}

export async function openShownTabMenu(app: AppDriver, label: string) {
	const tab = shownTab(label);
	if (tab === undefined) throw new Error(`no tab shows ${label}`);
	await openContextMenu(tab, app.contextMenu, `the ${label} tab`);
}

/** Opens a saved tab's repository in a new tab and waits for its label. */
export async function openInNewTab(
	app: AppDriver,
	tab: PersistedTab,
	label: string,
) {
	await app.newTab();
	await app.openByName(tab.repoPath ?? "");
	await app.elapseUntil(`the tab of ${label}`, () =>
		shownTab(label) ? true : null,
	);
	await app.settled();
}

export async function closeTab(app: AppDriver, label: string) {
	const item = shownTab(label)?.closest<HTMLElement>("[data-tab-id]");
	if (!item) throw new Error(`no tab shows ${label}`);

	await fireEvent.click(
		within(item).getByRole("button", { name: "Close tab" }),
	);
	await app.settled();
}

/** Opens the settings on the tab settings and returns the switch that groups
 *  each machine's tabs. */
export async function machineGroupingSwitch(app: AppDriver) {
	await app.events.settingsChosen();
	const dialog = await screen.findByRole("dialog", { name: "Settings" });
	await fireEvent.click(within(dialog).getByRole("option", { name: "Tabs" }));

	return within(dialog).getByRole("switch", {
		name: "Group each machine's tabs",
	});
}

export async function turnOffMachineGrouping(app: AppDriver) {
	await fireEvent.click(await machineGroupingSwitch(app));
	await fireEvent.click(
		within(screen.getByRole("dialog", { name: "Settings" })).getByRole(
			"button",
			{ name: "Close" },
		),
	);
	await app.settled();
}
