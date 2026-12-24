import { getContext } from "svelte";

export interface Scheduler {
	setTimeout(
		callback: () => void,
		delayMs: number,
		options?: TimerOptions,
	): number;
	clearTimeout(handle: number): void;
	currentTimeMs(): number;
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
	setTimeout: (callback, delayMs) => window.setTimeout(callback, delayMs),
	clearTimeout: (handle) => window.clearTimeout(handle),
};

export function getScheduler(): Scheduler {
	const scheduler = getContext<Scheduler | undefined>(SCHEDULER);
	if (!scheduler) throw new Error("Nothing handed this component a scheduler.");

	return scheduler;
}
