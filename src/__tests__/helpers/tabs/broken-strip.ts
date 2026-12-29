import { stripItems, type TabStrip } from "../../../lib/tabs/tab-strip.js";
import type { Tab } from "./tab-strips.js";

export function strayClosedChips(strip: TabStrip<Tab>): string[] {
	const items = stripItems(strip);
	const shown = items.filter(({ kind }) => kind === "closed");
	const inside = items.filter(
		(item, index) =>
			item.kind === "closed" &&
			strip.groups.some(
				({ members, folded }) =>
					!folded &&
					members.includes(items[index - 1]?.id ?? "") &&
					members.includes(items[index + 1]?.id ?? ""),
			),
	);

	return strip.closed
		.filter(
			({ id }) =>
				shown.filter((item) => item.id === id).length !== 1 ||
				inside.some((item) => item.id === id),
		)
		.map(({ id }) => id);
}

export function brokenRuns(strip: TabStrip<Tab>): string[] {
	const positions = strip.tabs.map(({ id }) => id);
	const held = strip.groups.flatMap(({ members }) => members);

	return strip.groups
		.filter(({ members }) => {
			const at = members.map((id) => positions.indexOf(id));
			return (
				members.length === 0 ||
				at.includes(-1) ||
				members.some((id) => held.indexOf(id) !== held.lastIndexOf(id)) ||
				at.some((position, index) => position !== at[0] + index)
			);
		})
		.map(({ id }) => id);
}
