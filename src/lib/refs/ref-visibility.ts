import type { RefVisibility } from "../command-arguments.js";

export const EVERYTHING_VISIBLE: RefVisibility = {
	hiddenRefs: [],
	hiddenStashes: [],
};

export function sameVisibility(a: RefVisibility, b: RefVisibility): boolean {
	return (
		sameMembers(a.hiddenRefs, b.hiddenRefs) &&
		sameMembers(a.hiddenStashes, b.hiddenStashes)
	);
}

function sameMembers(a: readonly string[], b: readonly string[]): boolean {
	return a.length === b.length && a.every((member, i) => member === b[i]);
}

export function withHidden(
	list: readonly string[],
	{
		members,
		hidden,
	}: { readonly members: readonly string[]; readonly hidden: boolean },
): string[] {
	const next = new Set(list);
	for (const member of members) {
		if (hidden) next.add(member);
		else next.delete(member);
	}

	return Array.from(next);
}

export function visibilityVerb(hidden: boolean): "Show" | "Hide" {
	return hidden ? "Show" : "Hide";
}

export type GroupState = "none" | "some" | "all";

export function groupState(
	hidden: ReadonlySet<string>,
	members: readonly string[],
): GroupState {
	const count = members.filter((member) => hidden.has(member)).length;
	if (count === 0) return "none";

	return count === members.length ? "all" : "some";
}

interface HideableRef {
	readonly refName: string;
	readonly isHead: boolean;
}

/**
 * The names of the refs a user may hide, which is every one but HEAD's own branch.
 *
 * Column 0, the WIP row and the head-lane extension all assume the checked-out branch is
 * in the walk. Leaving it out also lets its section read as "all" hidden.
 */
export function hideableNames(refs: readonly HideableRef[]): string[] {
	return refs.filter(({ isHead }) => !isHead).map(({ refName }) => refName);
}
