import { getContext } from "svelte";

export interface Scheduler {
	setTimeout(
		callback: () => void,
		delayMs: number,
		options?: TimerOptions,
	): number;
	clearTimeout(handle: number): void;
	/** Calls back just before the page next draws, with the time it draws at. */
	requestFrame(callback: (timeMs: number) => void): number;
	cancelFrame(handle: number): void;
	/** How long the page has run. Never goes back. */
	currentTimeMs(): number;
	/** The time of day, counted from 1970, which the user can set back. */
	wallTimeMs(): number;
}

export interface TimerOptions {
	readonly background?: boolean;
}

export const SCHEDULER = Symbol("scheduler");

/**
 * Resolves `window` per call rather than at import, so a suite that installs
 * `vi.useFakeTimers()` after this module loads still intercepts.
 */
export const realScheduler: Scheduler = {
	currentTimeMs: () => performance.now(),
	wallTimeMs: () => Date.now(),
	setTimeout: (callback, delayMs) => window.setTimeout(callback, delayMs),
	clearTimeout: (handle) => window.clearTimeout(handle),
	requestFrame: (callback) => window.requestAnimationFrame(callback),
	cancelFrame: (handle) => window.cancelAnimationFrame(handle),
};

export function getScheduler(): Scheduler {
	const scheduler = getContext<Scheduler | undefined>(SCHEDULER);
	if (!scheduler) throw new Error("Nothing handed this component a scheduler.");

	return scheduler;
}
