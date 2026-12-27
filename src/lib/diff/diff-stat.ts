// A fixed cap keeps a commit's bar the same width whatever else is on screen. The smallest
// width a nonzero side draws at is CSS in the component, since these are pure ratios.
const FULL_BAR_LINES = 1000;

export function diffBarFractions({
	insertions,
	deletions,
}: {
	readonly insertions: number;
	readonly deletions: number;
}): { addFrac: number; delFrac: number } {
	const total = insertions + deletions;
	if (total === 0) return { addFrac: 0, delFrac: 0 };

	const scale = Math.min(1, Math.log1p(total) / Math.log1p(FULL_BAR_LINES));
	return {
		addFrac: (scale * insertions) / total,
		delFrac: (scale * deletions) / total,
	};
}
