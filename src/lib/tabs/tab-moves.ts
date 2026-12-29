import { itemAt } from "../item-at.js";
import { removeFromGroup } from "./tab-groups.js";
import {
	type ClosedGroup,
	firstMember,
	groupOf,
	type Identified,
	indexOf,
	itemBefore,
	lastMember,
	moveAfter,
	moveBefore,
	moveGroupAfter,
	replaceGroup,
	type TabGroup,
	type TabStrip,
} from "./tab-strip.js";

export type TabStep = -1 | 1;

export function canMoveTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): boolean {
	const index = indexOf(strip.tabs, tabId);
	if (index === -1) return false;

	if (groupOf(strip.groups, tabId) !== undefined) return true;

	if (closedBeside(strip, tabId, step) !== undefined) return true;

	const to = index + step;

	return to >= 0 && to < strip.tabs.length;
}

export function moveTab<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): TabStrip<T> {
	if (!canMoveTab(strip, tabId, step)) return strip;

	const own = groupOf(strip.groups, tabId);
	if (own !== undefined) return moveMember(strip, tabId, own, step);

	const chip = closedBeside(strip, tabId, step);
	if (chip !== undefined) {
		return moveAfter(strip, tabId, {
			after: step === 1 ? chip.id : chip.after,
		});
	}

	const at = indexOf(strip.tabs, tabId);
	const neighbor = itemAt(strip.tabs, at + step).id;
	const target = groupOf(strip.groups, neighbor);
	if (target === undefined) return stepPast(strip, tabId, { step, neighbor });

	if (target.folded) {
		const farEnd = step === 1 ? lastMember(target) : firstMember(target);
		return stepPast(strip, tabId, { step, neighbor: farEnd });
	}

	const members =
		step === 1 ? [tabId, ...target.members] : [...target.members, tabId];

	return {
		...strip,
		groups: replaceGroup(strip.groups, { ...target, members }),
	};
}

export function canMoveGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	step: TabStep,
): boolean {
	const group = strip.groups.find(({ id }) => id === groupId);
	return group !== undefined && itemBeside(strip, group, step) !== null;
}

export function moveGroup<T extends Identified>(
	strip: TabStrip<T>,
	groupId: string,
	step: TabStep,
): TabStrip<T> {
	const group = strip.groups.find(({ id }) => id === groupId);
	if (group === undefined) return strip;

	const beside = itemBeside(strip, group, step);
	if (beside === null) return strip;

	const passed = groupOf(strip.groups, beside);
	if (step === 1) {
		return moveGroupAfter(strip, group, passed ? lastMember(passed) : beside);
	}

	const chip = strip.closed.find(({ id }) => id === beside);
	const after = chip
		? chip.after
		: itemBefore(strip, passed ? firstMember(passed) : beside);

	return moveGroupAfter(strip, group, after);
}

function itemBeside<T extends Identified>(
	strip: TabStrip<T>,
	group: TabGroup,
	step: TabStep,
): string | null {
	if (step === -1) return itemBefore(strip, firstMember(group));

	const last = lastMember(group);
	const chip = strip.closed.find(({ after }) => after === last);

	return chip?.id ?? strip.tabs[indexOf(strip.tabs, last) + 1]?.id ?? null;
}

function moveMember<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	own: TabGroup,
	step: TabStep,
): TabStrip<T> {
	const at = own.members.indexOf(tabId);
	const neighbor = own.members[at + step];
	if (neighbor === undefined) return removeFromGroup(strip, tabId);

	return {
		...stepPast(strip, tabId, { step, neighbor }),
		groups: replaceGroup(strip.groups, {
			...own,
			members: swapAt(own.members, at, at + step),
		}),
	};
}

function closedBeside<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	step: TabStep,
): ClosedGroup<T> | undefined {
	if (step === 1) return strip.closed.find(({ after }) => after === tabId);

	const before = itemBefore(strip, tabId);

	return strip.closed.find(({ id }) => id === before);
}

function stepPast<T extends Identified>(
	strip: TabStrip<T>,
	tabId: string,
	{ step, neighbor }: { readonly step: TabStep; readonly neighbor: string },
): TabStrip<T> {
	return step === 1
		? moveAfter(strip, tabId, { after: neighbor })
		: moveBefore(strip, tabId, { before: neighbor });
}

function swapAt<E>(items: readonly E[], one: number, other: number): E[] {
	return items.with(one, itemAt(items, other)).with(other, itemAt(items, one));
}
