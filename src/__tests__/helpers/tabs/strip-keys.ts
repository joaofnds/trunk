import type { TabGroup } from "../../../lib/tabs/tab-strip.js";
import { aTab, ShownTabStrip } from "./shown-tab-strip.js";

export const trunk = aTab("trunk");

export const other = aTab("other");

export const third = aTab("third");

const work: TabGroup = {
	id: "work",
	name: "Work",
	color: 1,
	folded: false,
	members: ["other"],
};

export function showGroups() {
	return ShownTabStrip.show({
		tabs: [trunk, other],
		groups: [work],
		closed: [
			{
				id: "old",
				name: "Old",
				color: 2,
				after: "other",
				tabs: [aTab("kept")],
			},
		],
	});
}

export function tabStopsIn({ list }: ShownTabStrip): HTMLElement[] {
	return Array.from(list.querySelectorAll("button")).filter(
		({ tabIndex }) => tabIndex === 0,
	);
}

export function showThree() {
	return ShownTabStrip.show({ tabs: [trunk, other, third] });
}
