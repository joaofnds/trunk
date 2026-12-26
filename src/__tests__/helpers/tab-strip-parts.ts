import { fireEvent, screen, within } from "@testing-library/svelte";

export function tabStrip(): HTMLElement {
	return screen.getByRole("tablist", { name: "Repository tabs" });
}

/** The strip from left to right, each group's chip in brackets. */
export function strip(): string[] {
	const items = tabStrip().querySelectorAll<HTMLElement>(
		'[role="tab"], [data-kind="chip"] > button, [data-kind="closed"] > button',
	);

	return Array.from(items, (item) =>
		item.role === "tab" ? textOf(item) : `[${item.getAttribute("aria-label")}]`,
	);
}

export function tabTexts(): string[] {
	return within(tabStrip()).getAllByRole("tab").map(textOf);
}

export function selectedTab(): string | undefined {
	return within(tabStrip())
		.queryAllByRole("tab", { selected: true })
		.map(textOf)
		.at(0);
}

/** The tab `name` names, whatever its name goes on to say of its repository. */
export function tabNamed(name: string | RegExp): HTMLElement {
	return screen.getByRole("tab", {
		name:
			typeof name === "string"
				? (whole) => `${whole}, `.startsWith(`${name}, `)
				: name,
	});
}

/** The tab reading `text`, whatever longer name assistive tech gives it. */
export function tabReading(text: string): HTMLElement | undefined {
	return within(tabStrip())
		.queryAllByRole("tab")
		.find((tab) => textOf(tab) === text);
}

/** What the strip draws around `tab`, its close and its marks included. */
export function itemAround(tab: HTMLElement): HTMLElement {
	const item = tab.closest<HTMLElement>("[data-tab-id]");
	if (!item) throw new Error(`the tab ${textOf(tab)} is outside the strip`);

	return item;
}

export function closeIn(item: HTMLElement): HTMLElement {
	return within(item).getByRole("button", { name: "Close tab" });
}

export function itemOf(name: string | RegExp): HTMLElement {
	return itemAround(tabNamed(name));
}

export function closeOf(name: string): HTMLElement {
	return closeIn(itemOf(name));
}

export function chipOf(group: string): HTMLElement {
	return screen.getByRole("button", { name: new RegExp(`^${group},`) });
}

export function closedChipOf(group: string): HTMLElement {
	return screen.getByRole("button", {
		name: new RegExp(`^${group}, .*, closed$`),
	});
}

export function laneOf(element: HTMLElement): string | undefined {
	return element
		.closest<HTMLElement>("[data-kind]")
		?.style.getPropertyValue("--lane");
}

export async function pickTab(name: string): Promise<void> {
	await fireEvent.mouseDown(tabNamed(name), { button: 0 });
}

export function textOf(element: HTMLElement): string {
	return element.textContent?.trim().replace(/\s+/g, " ") ?? "";
}
