// Direction is selection order, the first pick being Base, except for a shift-click
// range, which always compares parent(oldest) → newest so every commit in the range
// contributes its changes.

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

export function cmdClick(
	selection: SelectionState,
	oid: string,
): SelectionState {
	if (selection.compare) {
		const { baseOid, targetOid } = selection.compare;
		if (oid === baseOid) return { selectedOid: targetOid, compare: null };

		if (oid === targetOid && baseOid !== null) {
			return { selectedOid: baseOid, compare: null };
		}
	}
	if (selection.selectedOid === null) {
		return { selectedOid: oid, compare: null };
	}

	if (selection.selectedOid === oid) {
		return { selectedOid: null, compare: null };
	}

	return {
		selectedOid: selection.selectedOid,
		compare: {
			baseOid: selection.selectedOid,
			targetOid: oid,
			picked: [selection.selectedOid, oid],
		},
	};
}

/** `displayOrder` is newest first. */
export function shiftClick(
	selection: SelectionState,
	oid: string,
	displayOrder: readonly string[],
	firstParentOf: (oid: string) => string | null,
): SelectionState {
	const anchor = selection.selectedOid;
	if (anchor === null) return { selectedOid: oid, compare: null };

	if (anchor === oid) return selection;

	const anchorIndex = displayOrder.indexOf(anchor);
	const oidIndex = displayOrder.indexOf(oid);
	if (anchorIndex === -1 || oidIndex === -1) {
		return { selectedOid: oid, compare: null };
	}

	const oldest = anchorIndex > oidIndex ? anchor : oid;
	const newest = anchorIndex > oidIndex ? oid : anchor;

	return {
		selectedOid: anchor,
		compare: {
			baseOid: firstParentOf(oldest),
			targetOid: newest,
			picked: [anchor, oid],
		},
	};
}

export function swapCompare(selection: SelectionState): SelectionState {
	if (!selection.compare || selection.compare.baseOid === null) {
		return selection;
	}

	return {
		selectedOid: selection.selectedOid,
		compare: {
			baseOid: selection.compare.targetOid,
			targetOid: selection.compare.baseOid,
			picked: selection.compare.picked,
		},
	};
}
