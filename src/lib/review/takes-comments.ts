export function diffCanTakeComments(view: { compare: boolean }): boolean {
	return !view.compare;
}

export function diffTakesComments(view: {
	compare: boolean;
	reviewMode: boolean;
	threadsHidden: boolean;
}): boolean {
	if (!diffCanTakeComments(view)) return false;

	if (view.reviewMode) return true;

	return !view.threadsHidden;
}
