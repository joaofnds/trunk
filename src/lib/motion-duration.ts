/** `--duration-fast`, for an animation a script runs. */
export const FAST_MS = 150;

// Svelte's transitions run through the Web Animations API, outside CSS media rules.
export function motionDuration(milliseconds: number): number {
	return window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
		? 0
		: milliseconds;
}
