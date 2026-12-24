// Direction is selection order, the first pick being Base, except for a shift-click
// range, which always compares parent(oldest) → newest so every commit in the range
// contributes its changes.

/** What a click on a commit asks for: that commit alone, a comparison with the
 *  one selected, or the range from there. */
export type RowClick = "plain" | "compare" | "range";

interface ClickKeys {
	readonly metaKey: boolean;
	readonly ctrlKey: boolean;
	readonly shiftKey: boolean;
}

export function clickOf(held: ClickKeys): RowClick {
	if (held.metaKey || held.ctrlKey) return "compare";
	if (held.shiftKey) return "range";

	return "plain";
}

export interface ComparePair {
	/** `null` means the empty tree, for a range rooted at a root commit. */
	readonly baseOid: string | null;
	readonly targetOid: string;
	readonly picked: [string, string];
}

export interface ComparedCommits {
	readonly baseOid: string;
	readonly targetOid: string;
}

export interface SelectionState {
	readonly selectedOid: string | null;
	readonly compare: ComparePair | null;
}

export function plainClick(_s: SelectionState, oid: string): SelectionState {
	return { selectedOid: oid, compare: null };
}

export function cmdClick(s: SelectionState, oid: string): SelectionState {
	if (s.compare) {
		const { baseOid, targetOid } = s.compare;
		if (oid === baseOid) return { selectedOid: targetOid, compare: null };
		if (oid === targetOid && baseOid !== null) {
			return { selectedOid: baseOid, compare: null };
		}
	}
	if (s.selectedOid === null) return { selectedOid: oid, compare: null };
	if (s.selectedOid === oid) return { selectedOid: null, compare: null };
	return {
		selectedOid: s.selectedOid,
		compare: {
			baseOid: s.selectedOid,
			targetOid: oid,
			picked: [s.selectedOid, oid],
		},
	};
}

/** `displayOrder` is newest first. */
export function shiftClick(
	s: SelectionState,
	oid: string,
	displayOrder: readonly string[],
	firstParentOf: (oid: string) => string | null,
): SelectionState {
	const anchor = s.selectedOid;
	if (anchor === null) return { selectedOid: oid, compare: null };
	if (anchor === oid) return s;
	const anchorIdx = displayOrder.indexOf(anchor);
	const oidIdx = displayOrder.indexOf(oid);
	if (anchorIdx === -1 || oidIdx === -1) {
		return { selectedOid: oid, compare: null };
	}
	const oldest = anchorIdx > oidIdx ? anchor : oid;
	const newest = anchorIdx > oidIdx ? oid : anchor;
	return {
		selectedOid: anchor,
		compare: {
			baseOid: firstParentOf(oldest),
			targetOid: newest,
			picked: [anchor, oid],
		},
	};
}

export function swapCompare(s: SelectionState): SelectionState {
	if (!s.compare || s.compare.baseOid === null) return s;
	return {
		selectedOid: s.selectedOid,
		compare: {
			baseOid: s.compare.targetOid,
			targetOid: s.compare.baseOid,
			picked: s.compare.picked,
		},
	};
}
