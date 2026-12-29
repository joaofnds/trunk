import { basename } from "node:path";
import { fireEvent, screen, within } from "@testing-library/svelte";
import { tabReading } from "../../../src/__tests__/helpers/tab-strip-parts.js";
import {
	type MachineMemory,
	NO_MACHINES,
} from "../../../src/lib/tabs/machine-groups.js";
import type { TabInfo } from "../../../src/lib/tabs/tab-info.js";
import type { TabGroup } from "../../../src/lib/tabs/tab-strip.js";
import { setup } from "../harness/index.js";
import { openContextMenu } from "./dom.js";
import type { AppDriver } from "./index.js";
import { launch, seedRepositories } from "./saved-tabs.js";

export async function onDelta(names: readonly string[]) {
	const app = await setup({ otherMachines: true });
	await app.settled();
	const seeded = await seedRepositories(app, names);
	const tabs = new Map<string, TabInfo>();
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

export async function launchedWithDeltaAway() {
	const onDeltaToo = await onDelta(["First", "Second", "Third"]);
	const { app, tab } = onDeltaToo;
	await app.machines.deltaStopsAnswering();
	await launch(app, {
		open: [tab("Second"), tab("Third"), tab("First")],
		machines: NO_MACHINES,
	});

	return onDeltaToo;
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

export async function openShownTabMenu(app: AppDriver, label: string) {
	const tab = tabReading(label);
	if (tab === undefined) throw new Error(`no tab shows ${label}`);

	await openContextMenu(tab, app.contextMenu, `the ${label} tab`);
}

export async function openInNewTab(
	app: AppDriver,
	tab: TabInfo,
	label: string,
) {
	await app.newTab();
	await app.openByName(tab.repoPath ?? "");
	await app.elapseUntil(`the tab of ${label}`, () => tabReading(label));
	await app.settled();
}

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
