/**
 * Which refs the user has hidden from the graph.
 *
 * Mirrors the Rust `RefVisibility` field for field, because the whole value crosses the
 * `set_ref_visibility` boundary. Hiding a ref takes its pill and every commit only it
 * reaches out of the graph.
 *
 * Every hidden thing is named here individually. The sidebar's section and remote toggles
 * are bulk actions over the rows they cover, not rules of their own: a row is hidden if and
 * only if it appears in one of these lists. That is what keeps the sidebar honest — the eye
 * on a row always shows that row's own state, and a group icon can never contradict the
 * rows beneath it (João, 2026-09-02).
 */
export interface RefVisibility {
	/** Full ref names, as `RefLabel.name` carries them. */
	readonly hiddenRefs: string[];
	/** Stash commit OIDs. A stash has no stable name, so it is keyed by its commit. */
	readonly hiddenStashes: string[];
}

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

/** The hidden list once every member is on it, or once none is. */
export function withHidden(
	list: readonly string[],
	members: readonly string[],
	hidden: boolean,
): string[] {
	const next = new Set(list);
	for (const member of members) {
		if (hidden) next.add(member);
		else next.delete(member);
	}

	return [...next];
}

/**
 * What clicking a visibility toggle will do, for its accessible name.
 *
 * The label states the action, not the state: a crossed-out eye on a hidden row reads
 * "Show topic", because that is what the click does.
 */
export function visibilityVerb(hidden: boolean): "Show" | "Hide" {
	return hidden ? "Show" : "Hide";
}

/**
 * How much of a sidebar group is hidden, which is all its toggle needs to render.
 *
 * Derived from the rows rather than stored, so the icon on a section or a remote always
 * agrees with the eyes beneath it.
 */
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
