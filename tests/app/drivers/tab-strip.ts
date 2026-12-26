import { fireEvent, screen } from "@testing-library/svelte";
import {
	chipOf,
	closeIn,
	itemAround,
	tabNamed,
	tabReading,
} from "../../../src/__tests__/helpers/tab-strip-parts.js";
import { openContextMenu } from "./dom.js";
import type { AppDriver } from "./index.js";

export async function closeTab(app: AppDriver, label: string) {
	const tab = tabReading(label);
	if (!tab) throw new Error(`no tab shows ${label}`);

	await fireEvent.click(closeIn(itemAround(tab)));
	await app.settled();
}

export async function openTabMenu(app: AppDriver, name: string) {
	await openContextMenu(tabNamed(name), app.contextMenu, `the ${name} tab`);
}

export async function closeGroup(app: AppDriver, name: string) {
	await fireEvent.contextMenu(chipOf(name));
	await fireEvent.click(screen.getByRole("button", { name: "Close Group" }));
	await app.settled();
}
