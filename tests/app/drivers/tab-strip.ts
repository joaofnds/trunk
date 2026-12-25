import { fireEvent, screen, within } from "@testing-library/svelte";
import { openContextMenu } from "./dom.js";
import type { AppDriver } from "./index.js";

export function tabStrip(): HTMLElement {
	return screen.getByRole("tablist", { name: "Repository tabs" });
}

export function strip(): string[] {
	const list = tabStrip();
	return Array.from(
		list.querySelectorAll<HTMLElement>(
			'[role="tab"], [data-kind="chip"] > button, [data-kind="closed"] > button',
		),
	).map((item) =>
		item.role === "tab"
			? (item.textContent?.trim() ?? "")
			: `[${item.getAttribute("aria-label")}]`,
	);
}

export function laneOf(element: HTMLElement): string | undefined {
	return element
		.closest<HTMLElement>("[data-kind]")
		?.style.getPropertyValue("--lane");
}

export function selectedTab(): string | undefined {
	return within(tabStrip())
		.getByRole("tab", { selected: true })
		.textContent?.trim();
}

export function shownTab(label: string): HTMLElement | undefined {
	return within(tabStrip())
		.queryAllByRole("tab")
		.find((tab) => tab.textContent?.trim() === label);
}

export async function pickTab(name: string) {
	await fireEvent.mouseDown(screen.getByRole("tab", { name }), { button: 0 });
}

export async function closeTab(app: AppDriver, label: string) {
	const item = shownTab(label)?.closest<HTMLElement>("[data-tab-id]");
	if (!item) throw new Error(`no tab shows ${label}`);

	await fireEvent.click(
		within(item).getByRole("button", { name: "Close tab" }),
	);
	await app.settled();
}

export function chip(name: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${name},`) });
}

export function closedChip(name: string): HTMLElement {
	return screen.getByRole("button", {
		name: new RegExp(`^${name}, .*, closed$`),
	});
}

export async function openTabMenu(app: AppDriver, name: string) {
	await openContextMenu(
		screen.getByRole("tab", { name }),
		app.contextMenu,
		`the ${name} tab`,
	);
}

export async function closeGroup(app: AppDriver, name: string) {
	await fireEvent.contextMenu(chip(name));
	await fireEvent.click(screen.getByRole("button", { name: "Close Group" }));
	await app.settled();
}
