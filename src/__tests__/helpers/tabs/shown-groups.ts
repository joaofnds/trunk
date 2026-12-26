import { screen } from "@testing-library/svelte";
import type { TabGroup } from "../../../lib/tabs/tab-strip.js";
import { aTab, ShownTabStrip } from "./shown-tab-strip.js";

const tabs = ["trunk", "atlas", "web", "dotfiles"].map((name) => aTab(name));

export function itemLabelsIn({ list }: ShownTabStrip): string[] {
	const items = list.querySelectorAll<HTMLElement>(
		'[role="tab"], button[aria-expanded]',
	);
	return Array.from(items).map(
		(item) => item.getAttribute("aria-label") ?? item.textContent?.trim() ?? "",
	);
}

export function showGroup(group: TabGroup, editing: string | null = null) {
	return ShownTabStrip.show({ tabs, groups: [group], editing });
}

export function groupEditor(): HTMLElement | null {
	return screen.queryByRole("dialog", { name: "Edit group" });
}
