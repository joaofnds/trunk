// A fixed cap keeps a commit's bar the same length whatever else is on screen.
const FULL_BAR_LINES = 1000;

export function diffBarShare(lines: number): number {
	return Math.min(1, Math.log1p(lines) / Math.log1p(FULL_BAR_LINES));
}
