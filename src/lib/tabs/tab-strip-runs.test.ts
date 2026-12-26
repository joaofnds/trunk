import { describe, expect, it } from "vitest";
import {
	brokenRuns,
	strayClosedChips,
} from "../../__tests__/helpers/tabs/broken-strip.js";
import {
	chip,
	folded,
	grouped,
	type Tab,
	tab,
	withClosedChips,
} from "../../__tests__/helpers/tabs/tab-strips.js";
import { closeGroup, forgetGroup } from "./closed-groups.js";
import { dropGroup, dropTab } from "./tab-drops.js";
import { addToGroup, addToNewGroup, removeTab } from "./tab-groups.js";
import { moveGroup, moveTab } from "./tab-moves.js";
import {
	groupOf,
	type StripItem,
	stripItems,
	type TabStrip,
} from "./tab-strip.js";

describe("a group's run", () => {
	const ids = ["a", "b", "c", "d", "e", "f", "g"];
	const runs = { work: ["b", "c", "d"], play: ["f", "g"] };
	const strips = {
		open: grouped(ids, runs),
		folded: folded(grouped(ids, runs), "play"),
		lone: grouped(ids, { work: ["b"], play: ["f", "g"] }),
		closed: withClosedChips(ids, runs),
	};

	function slots(strip: TabStrip<Tab>, moving: StripItem) {
		const items = stripItems(strip).filter(
			(item) => item.kind !== moving.kind || item.id !== moving.id,
		);
		return [null, ...items].map((previous, index) => ({
			previous,
			next: items[index] ?? null,
		}));
	}

	const operations = Object.entries(strips).flatMap(([state, strip]) => [
		...ids.flatMap((id) => [
			{ name: `${state}: move ${id} left`, run: () => moveTab(strip, id, -1) },
			{ name: `${state}: move ${id} right`, run: () => moveTab(strip, id, 1) },
			{ name: `${state}: close ${id}`, run: () => removeTab(strip, id) },
			{
				name: `${state}: add ${id} to a new group`,
				run: () => addToNewGroup(strip, { tabId: id, groupId: "new" }, []),
			},
			...strip.groups.map((group) => ({
				name: `${state}: add ${id} to ${group.id}`,
				run: () => addToGroup(strip, { tabId: id, groupId: group.id }),
			})),
			...slots(strip, tab(id)).flatMap(({ previous, next }) =>
				(["join-group", "outside"] as const).map((trailing) => ({
					name: `${state}: drop ${id} after ${previous?.id ?? "the start"}, ${trailing}`,
					run: () => dropTab(strip, id, { previous, next, trailing }),
				})),
			),
		]),
		...strip.groups.flatMap((group) => [
			...slots(strip, chip(group.id)).map(({ previous, next }) => ({
				name: `${state}: drop ${group.id} after ${previous?.id ?? "the start"}`,
				run: () => dropGroup(strip, group.id, { previous, next }),
			})),
			{
				name: `${state}: move ${group.id} left`,
				run: () => moveGroup(strip, group.id, -1),
			},
			{
				name: `${state}: move ${group.id} right`,
				run: () => moveGroup(strip, group.id, 1),
			},
			{
				name: `${state}: close ${group.id}`,
				run: () => closeGroup(strip, group.id),
			},
		]),
		...strip.closed.map((group) => ({
			name: `${state}: forget ${group.id}`,
			run: () => forgetGroup(strip, group.id),
		})),
	]);

	it.each(operations)("stays whole after $name", ({ run }) => {
		const result = run();

		expect(brokenRuns(result)).toEqual([]);
	});

	it.each(operations)(
		"shows each closed chip once, outside every run, after $name",
		({ run }) => {
			const result = run();

			expect(strayClosedChips(result)).toEqual([]);
		},
	);

	const dropsInPlace = Object.entries(strips).flatMap(([state, strip]) => {
		const items = stripItems(strip);
		const dragged = items.filter(({ kind }) => kind !== "closed");
		return dragged.map((item) => ({
			name: `${state}: ${item.kind} ${item.id}`,
			strip,
			run: () => {
				const at = items.indexOf(item);
				const previous = items[at - 1] ?? null;
				const next = items[at + 1] ?? null;
				const trailing = groupOf(strip.groups, item.id)
					? "join-group"
					: "outside";
				return item.kind === "chip"
					? dropGroup(strip, item.id, { previous, next })
					: dropTab(strip, item.id, { previous, next, trailing });
			},
		}));
	});

	it.each(dropsInPlace)(
		"stays as it was when the $name is dropped where it stood",
		({ strip, run }) => {
			expect(run()).toEqual(strip);
		},
	);
});
